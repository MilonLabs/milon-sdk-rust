//! Account authorization and signing for SDK transactions (Transaction v3).

use super::AccountSignature;
use crate::{Bitmap64, ChainId, TxHash};
use milon_crypto::{
    Address, PublicKey,
    error::{Error as CryptoError, Result as CryptoResult},
    secretkey::SecretKey,
};

/// Account signing mode, using a direct public key or key slots in an on-chain multisig account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountSigMode {
    Pubkey(PublicKey),
    MultisigKey { index: u8, public_key: PublicKey },
}

impl AccountSignature {
    /// Signs the account authorization message for the selected signing mode.
    pub fn sign(
        chain_id: ChainId,
        owner: &Address,
        secret_key: &SecretKey,
        auth_bit: Bitmap64,
        tx_hash: &TxHash,
        ix_part: &[(u8, TxHash)],
        mode: AccountSigMode,
    ) -> CryptoResult<Self> {
        let (public_key, sig_bit, pubkey) = match mode {
            AccountSigMode::Pubkey(public_key) => {
                if Address::from_public_key(&public_key) != *owner {
                    return Err(CryptoError::InvalidPublicKey);
                }
                (public_key, Bitmap64::default(), Some(public_key))
            },
            AccountSigMode::MultisigKey { index, public_key } => {
                assert!(index < Bitmap64::BITS);
                (public_key, Bitmap64::from_raw(1 << index), None)
            },
        };
        let unsigned = Self {
            auth_bit,
            sig_bit,
            signatures: Vec::new(),
            pubkey,
        };
        let message = unsigned.hash_message(chain_id, owner, tx_hash, ix_part);
        let signature = secret_key.sign_for(&public_key, message.as_bytes())?;
        Ok(Self {
            signatures: vec![signature],
            ..unsigned
        })
    }
}
