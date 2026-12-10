//! SDK transaction wire types for Transaction v3.

use crate::{Bitmap64, ChainId, PackedInstruction, TxHash};
use milon_crypto::{Address, PublicKey, hash32_hasher, signature::Signature};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

mod error;
mod history;
pub mod receipt;
mod signing;
mod vote;
mod wire;

pub use error::TxErrorResp;
pub use history::{EventData, TransactionHistory, TransactionReceipt};
pub use receipt::{
    AccessRecord, AccessValue, DecodeError, DecodedResponse, FRAMED_DYNAMIC_WIRE_MAGIC, Receipt,
    ResponseDecodeResult, ResponseDecoder, SignerRequirement, SimulationReceipt, TxFailure,
    TxHistory, TxHistoryView, TxReceipt, TxReceiptView, TxSignature,
    decode_simulate_transaction_response, decode_transaction_history,
    decode_transaction_history_prefix,
};
pub use signing::AccountSigMode;
pub use vote::{VOTE_PROPOSAL_HASH_DOMAIN, vote_proposal_hash};

pub const IX_HASH_DOMAIN: &[u8] = b"milon.ix.v1";
pub const TX_HASH_DOMAIN: &[u8] = b"milon.tx.v1";
pub const TX_AUTH_DOMAIN: &[u8] = b"milon.tx.auth.v1";
pub const AUTH_VOTE_BIT: u8 = 62;
pub const AUTH_PAYER_BIT: u8 = 63;
pub const MAX_IX_COUNT: usize = 62;

/// Account signatures. `auth_bit` marks payer and instruction authorizations, and `sig_bit` marks multisig keys.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSignature {
    pub auth_bit: Bitmap64,
    pub sig_bit: Bitmap64,
    pub signatures: Vec<Signature>,
    pub pubkey: Option<PublicKey>,
}

impl AccountSignature {
    #[inline]
    /// Creates a signature entry backed by a public key.
    pub fn new_with_pubkey(signature: Signature, pubkey: PublicKey) -> Self {
        Self {
            auth_bit: Bitmap64::default(),
            sig_bit: Bitmap64::default(),
            signatures: vec![signature],
            pubkey: Some(pubkey),
        }
    }

    #[inline]
    /// Creates a signature entry for a multisignature key slot.
    pub fn new(index: u8, signature: Signature) -> Self {
        assert!(index < Bitmap64::BITS);
        Self {
            auth_bit: Bitmap64::default(),
            sig_bit: Bitmap64::from_raw(1 << index),
            signatures: vec![signature],
            pubkey: None,
        }
    }

    /// Inserts a multisignature key entry in ascending slot order.
    pub fn add(&mut self, index: u8, signature: Signature) -> milon_crypto::error::Result<()> {
        self.add_multisig_key(index, signature)
    }

    /// Inserts a multisignature key. A rejected insert leaves the signature unchanged.
    pub fn add_multisig_key(
        &mut self,
        index: u8,
        signature: Signature,
    ) -> milon_crypto::error::Result<()> {
        if index >= Bitmap64::BITS
            || self.pubkey.is_some()
            || self.sig_bit.test(index)
            || self.sig_bit.raw().count_ones() as usize != self.signatures.len()
        {
            return Err(milon_crypto::error::Error::InvalidSignature);
        }
        let lower_slots = self.sig_bit.raw() & ((1u64 << index) - 1);
        self.signatures
            .insert(lower_slots.count_ones() as usize, signature);
        self.sig_bit = self.sig_bit.set(index);
        Ok(())
    }

    #[inline]
    /// Creates authorization for one instruction index.
    pub fn auth_ix(index: u8) -> Bitmap64 {
        assert!(index < AUTH_VOTE_BIT);
        Bitmap64::from_raw(1 << index)
    }

    #[inline]
    /// Creates authorization for the payer bit.
    pub fn auth_payer() -> Bitmap64 {
        Bitmap64::from_raw(1 << AUTH_PAYER_BIT)
    }

    #[inline]
    /// Creates authorization for one instruction and the payer.
    pub fn auth_ix_and_payer(index: u8) -> Bitmap64 {
        Bitmap64::from_raw(Self::auth_ix(index).raw() | Self::auth_payer().raw())
    }

    /// Creates authorization for a collection of instruction indices.
    pub fn auth_ixes(indices: impl IntoIterator<Item = u8>) -> Bitmap64 {
        let mut raw = 0u64;
        for index in indices {
            assert!(index < AUTH_VOTE_BIT);
            raw |= 1 << index;
        }
        Bitmap64::from_raw(raw)
    }

    /// Creates vote authorization for a collection of instruction indices.
    pub fn auth_vote_ixes(indices: impl IntoIterator<Item = u8>) -> Bitmap64 {
        Bitmap64::from_raw(Self::auth_ixes(indices).raw() | (1 << AUTH_VOTE_BIT))
    }

    #[inline]
    /// Creates an unsigned account signature with the supplied authorization.
    pub fn unsigned(auth_bit: Bitmap64) -> Self {
        Self {
            auth_bit,
            ..Self::default()
        }
    }

    #[inline]
    /// Returns whether this signature authorizes the instruction at `index`.
    pub fn authorizes_ix(&self, index: u8) -> bool {
        self.auth_bit.test(index)
    }

    #[inline]
    /// Returns whether this signature authorizes the transaction payer.
    pub fn authorizes_payer(&self) -> bool {
        self.auth_bit.test(AUTH_PAYER_BIT)
    }

    /// Collects hashes for the instruction bits authorized by `auth_bit`.
    pub fn collect_ix_hashes(auth_bit: Bitmap64, ix_hashes: &[TxHash]) -> Vec<(u8, TxHash)> {
        let mut selected = Vec::new();
        let mut remaining = auth_bit.raw();
        while remaining != 0 {
            let index = remaining.trailing_zeros() as u8;
            remaining &= remaining - 1;
            if index < AUTH_VOTE_BIT && usize::from(index) < ix_hashes.len() {
                selected.push((index, ix_hashes[usize::from(index)]));
            }
        }
        selected
    }

    /// Computes the account-signing message for the supplied transaction hashes.
    pub fn hash_message(
        &self,
        chain_id: ChainId,
        owner: &Address,
        tx_hash: &TxHash,
        ix_hashes: &[(u8, TxHash)],
    ) -> TxHash {
        let mut hasher = hash32_hasher(TX_AUTH_DOMAIN);
        hasher.update(&chain_id.to_be_bytes());
        hasher.update(&owner.digest);
        hasher.update(&self.auth_bit.raw().to_le_bytes());
        hasher.update(tx_hash.as_bytes());
        for (_, hash) in ix_hashes {
            hasher.update(hash.as_bytes());
        }
        TxHash::from(*hasher.finalize().as_bytes())
    }
}

/// SDK transaction. Postcard encodes a format byte followed by the transaction body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transaction {
    pub stamp: u64,
    /// Default gas payer for instructions without an explicit payer.
    pub payer: Option<Address>,
    pub instructions: Vec<PackedInstruction>,
    pub signatures: Vec<(Address, AccountSignature)>,
    chain_id: ChainId,
}

impl Transaction {
    /// Creates an unsigned transaction with a zero stamp.
    pub fn new(chain_id: ChainId, instructions: Vec<PackedInstruction>) -> Self {
        Self::new_with_stamp(
            chain_id,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock before Unix epoch")
                .as_millis() as u64,
            None,
            instructions,
        )
    }

    /// Creates an unsigned transaction with explicit stamp and payer metadata.
    pub fn new_with_stamp(
        chain_id: ChainId,
        stamp: u64,
        payer: Option<Address>,
        instructions: Vec<PackedInstruction>,
    ) -> Self {
        assert!(instructions.len() <= MAX_IX_COUNT);
        Self {
            stamp,
            payer,
            instructions,
            signatures: Vec::new(),
            chain_id,
        }
    }

    #[inline]
    /// Returns the transaction chain identifier.
    pub const fn chain_id(&self) -> ChainId {
        self.chain_id
    }

    #[inline]
    /// Borrows the packed instructions in transaction order.
    pub fn instructions(&self) -> &[PackedInstruction] {
        &self.instructions
    }

    #[inline]
    /// Returns the transaction stamp.
    pub const fn stamp(&self) -> u64 {
        self.stamp
    }

    #[inline]
    /// Borrows all account signatures in signing order.
    pub fn signatures(&self) -> &[(Address, AccountSignature)] {
        &self.signatures
    }

    #[inline]
    /// Replaces an existing signature for `owner`, or appends one.
    pub fn add_signature(&mut self, owner: Address, signature: AccountSignature) {
        self.push_signature(owner, signature);
    }

    /// Appends an account signature without merging existing entries.
    pub fn push_signature(&mut self, owner: Address, signature: AccountSignature) {
        debug_assert!(
            !self
                .signatures
                .iter()
                .any(|(signature_owner, _)| *signature_owner == owner),
            "duplicate signature owner"
        );
        self.signatures.push((owner, signature));
    }

    /// Appends a borrowed slice of account signatures.
    pub fn push_signatures(&mut self, entries: &[(Address, AccountSignature)]) {
        for (owner, signature) in entries {
            self.push_signature(*owner, signature.clone());
        }
    }

    /// Creates a transaction and appends the supplied signatures.
    pub fn from_signed(
        chain_id: ChainId,
        stamp: u64,
        payer: Option<Address>,
        instructions: Vec<PackedInstruction>,
        signatures: &[(Address, AccountSignature)],
    ) -> Self {
        let mut transaction = Self::new_with_stamp(chain_id, stamp, payer, instructions);
        transaction.push_signatures(signatures);
        transaction
    }

    /// Computes the instruction hash for every packed instruction.
    pub fn ix_hashes(&self) -> Vec<TxHash> {
        self.instructions
            .iter()
            .map(|packed| packed.ix_hash(self.chain_id))
            .collect()
    }

    /// Computes the transaction hash from its current instructions and metadata.
    pub fn tx_hash(&self) -> TxHash {
        let ix_hashes = self.ix_hashes();
        self.tx_hash_with_ix_hashes(&ix_hashes)
    }

    /// Computes the transaction hash using precomputed instruction hashes.
    pub fn tx_hash_with_ix_hashes(&self, ix_hashes: &[TxHash]) -> TxHash {
        let mut hasher = hash32_hasher(TX_HASH_DOMAIN);
        hasher.update(&self.chain_id.to_be_bytes());
        hasher.update(&self.stamp.to_be_bytes());
        if let Some(payer) = self.payer {
            hasher.update(&payer.digest);
        }
        for hash in ix_hashes {
            hasher.update(hash.as_bytes());
        }
        TxHash::from(*hasher.finalize().as_bytes())
    }

    #[inline]
    /// Serializes the transaction using the protocol wire format.
    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("transaction postcard encode")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    const TEST_CHAIN_ID: ChainId = ChainId::new(900_000_001);

    #[test]
    fn multisig_add_orders_signatures_and_leaves_state_intact_on_invalid_slots() {
        let sign = |tag| Signature::ED25519([tag; 64].into());
        let mut account = AccountSignature::new(63, sign(63));
        account.add(0, sign(0)).unwrap();
        account.add_multisig_key(5, sign(5)).unwrap();
        assert_eq!(account.sig_bit.raw(), (1 << 63) | (1 << 5) | 1);
        assert_eq!(account.signatures, [sign(0), sign(5), sign(63)]);
        let valid = account.clone();
        for index in [5, 64] {
            assert!(account.add(index, sign(1)).is_err());
            assert_eq!(account, valid);
        }
    }

    #[test]
    fn auth_vote_ixes_sets_vote_bit_and_instruction_bits() {
        let auth_bit = AccountSignature::auth_vote_ixes([0, 2, 5]);

        assert!(auth_bit.test(0));
        assert!(auth_bit.test(2));
        assert!(auth_bit.test(5));
        assert!(auth_bit.test(AUTH_VOTE_BIT));
        assert_eq!(auth_bit.raw().count_ones(), 4);
    }

    #[test]
    fn authorization_helpers_reject_reserved_bits() {
        for reserved_bit in [AUTH_VOTE_BIT, AUTH_PAYER_BIT] {
            assert!(std::panic::catch_unwind(|| AccountSignature::auth_ix(reserved_bit)).is_err());
            assert!(
                std::panic::catch_unwind(|| AccountSignature::auth_ix_and_payer(reserved_bit))
                    .is_err()
            );
            assert!(
                std::panic::catch_unwind(|| AccountSignature::auth_ixes([reserved_bit])).is_err()
            );
            assert!(
                std::panic::catch_unwind(|| AccountSignature::auth_vote_ixes([reserved_bit]))
                    .is_err()
            );
        }
    }

    #[test]
    fn transaction_instruction_count_accepts_maximum_and_rejects_reserved_capacity() {
        assert_eq!(MAX_IX_COUNT, 62);

        let instructions = (0..62)
            .map(|index| PackedInstruction::new(vec![index as u8]))
            .collect::<Vec<_>>();
        let transaction = Transaction::new_with_stamp(TEST_CHAIN_ID, 42, None, instructions);

        assert_eq!(transaction.instructions().len(), 62);
        assert!(
            std::panic::catch_unwind(|| {
                Transaction::new_with_stamp(
                    TEST_CHAIN_ID,
                    42,
                    None,
                    (0..63)
                        .map(|index| PackedInstruction::new(vec![index as u8]))
                        .collect(),
                )
            })
            .is_err()
        );
    }

    #[test]
    fn collect_ix_hashes_skips_reserved_authorization_bits() {
        let ix_hashes = (0..=AUTH_PAYER_BIT)
            .map(|index| TxHash::new([index; 32]))
            .collect::<Vec<_>>();
        let auth_bit = Bitmap64::from_raw((1 << 0) | (1 << AUTH_VOTE_BIT) | (1 << AUTH_PAYER_BIT));

        assert_eq!(
            AccountSignature::collect_ix_hashes(auth_bit, &ix_hashes),
            vec![(0, TxHash::new([0; 32]))]
        );
    }

    #[test]
    fn transaction_hash_changes_with_chain_id() {
        let payer = Some(Address::from_bytes(&[7u8; 20]).unwrap());
        let left =
            Transaction::new_with_stamp(ChainId::new(1), 42, payer, vec![PackedInstruction::new(
                vec![1, 2, 3],
            )]);
        let right =
            Transaction::new_with_stamp(ChainId::new(2), 42, payer, vec![PackedInstruction::new(
                vec![1, 2, 3],
            )]);

        assert_ne!(left.tx_hash(), right.tx_hash());
    }

    #[derive(Deserialize)]
    struct WireTransaction {
        stamp: u64,
        payer: Option<Address>,
        instructions: Vec<Vec<u8>>,
        signatures: Vec<(Address, AccountSignature)>,
    }

    #[test]
    fn transaction_postcard_matches_v3_wire() {
        let payer = Some(Address::from_bytes(&[7u8; 20]).unwrap());
        let transaction =
            Transaction::new_with_stamp(TEST_CHAIN_ID, 42, payer, vec![PackedInstruction::new(
                vec![1, 2, 3],
            )]);
        let (format, decoded): (u8, WireTransaction) =
            postcard::from_bytes(&transaction.to_bytes()).unwrap();

        assert_eq!(format, 0x00);
        assert_eq!(decoded.stamp, 42);
        assert_eq!(decoded.payer, payer);
        assert_eq!(decoded.instructions[0], vec![1, 2, 3]);
        assert!(decoded.signatures.is_empty());
    }

    #[test]
    fn transaction_postcard_decodes_base_and_rejects_unknown_format() {
        // Base format, stamp 42, no payer, one three-byte instruction, no signatures.
        let mut node_wire = [0x00, 42, 0, 1, 3, 1, 2, 3, 0];
        let transaction: Transaction = postcard::from_bytes(&node_wire).unwrap();
        assert_eq!(transaction.stamp(), 42);
        assert_eq!(transaction.chain_id(), ChainId::default());
        assert_eq!(transaction.instructions()[0].as_slice(), &[1, 2, 3]);

        node_wire[0] = 0xFF;
        assert!(postcard::from_bytes::<Transaction>(&node_wire).is_err());
    }
}
