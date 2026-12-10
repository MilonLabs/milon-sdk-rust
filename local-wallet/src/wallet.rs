//! Maintains the copy-on-write registry of accounts controlled by a local wallet.

use crate::{
    AccountSigners, LocalSigner, Mnemonic, MultisigAccount, MultisigSlot, PreparedSigningPlan,
    Result, SignatureAlgorithm, Signer, WalletError,
    account::WalletAccount,
    plan::{AuthorizationResolution, SignerSelection, SigningPlanInput, select_chain_signers},
};
use milon_crypto::{Address, PublicKey, secretkey::SecretKey};
use milon_primitives::{
    AccountAuthorization, AccountSignature, Bitmap64, SigningPlan, Transaction,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// A collection of locally controlled signing accounts.
#[derive(Clone)]
pub struct LocalWallet {
    accounts: Arc<BTreeMap<Address, WalletAccount>>,
    default_account: Address,
}
impl LocalWallet {
    /// Creates a wallet whose initial signer is also its default account.
    pub fn new(default_signer: LocalSigner) -> Self {
        let default_account = default_signer.address();
        let accounts = BTreeMap::from([(
            default_account,
            WalletAccount::Single(Arc::new(default_signer)),
        )]);
        Self {
            accounts: Arc::new(accounts),
            default_account,
        }
    }

    /// Creates a wallet from a mnemonic using Milon's default derivation path.
    pub fn from_mnemonic(
        mnemonic: &Mnemonic,
        passphrase: &str,
        account: u32,
        algorithm: SignatureAlgorithm,
    ) -> Result<Self> {
        let signer = LocalSigner::from_mnemonic(mnemonic, passphrase, account, algorithm)?;
        Ok(Self::new(signer))
    }

    /// Parses a BIP39 phrase and creates a wallet using Milon's default derivation path.
    pub fn from_phrase(
        phrase: &str,
        passphrase: &str,
        account: u32,
        algorithm: SignatureAlgorithm,
    ) -> Result<Self> {
        let mnemonic = Mnemonic::from_phrase(phrase)?;
        Self::from_mnemonic(&mnemonic, passphrase, account, algorithm)
    }

    /// Creates a wallet containing one validated multisignature account.
    pub fn new_multisig(owner: Address, slots: Vec<MultisigSlot>, threshold: u8) -> Result<Self> {
        let account = MultisigAccount::new(owner, threshold, slots)?;
        Ok(Self {
            accounts: Arc::new(BTreeMap::from([(owner, WalletAccount::Multisig(account))])),
            default_account: owner,
        })
    }

    /// Registers a local single-signature account.
    pub fn register_signer(&mut self, signer: impl Into<Arc<LocalSigner>>) -> Result<()> {
        let signer = signer.into();
        let owner = signer.address();
        if self.accounts.contains_key(&owner) {
            return Err(WalletError::DuplicateAccount(owner));
        }
        Arc::make_mut(&mut self.accounts).insert(owner, WalletAccount::Single(signer));
        Ok(())
    }

    /// Registers a validated local multisignature account.
    pub fn register_multisig(
        &mut self,
        owner: Address,
        threshold: u8,
        slots: Vec<MultisigSlot>,
    ) -> Result<()> {
        if self.accounts.contains_key(&owner) {
            return Err(WalletError::DuplicateAccount(owner));
        }
        let account = MultisigAccount::new(owner, threshold, slots)?;
        Arc::make_mut(&mut self.accounts).insert(owner, WalletAccount::Multisig(account));
        Ok(())
    }

    /// Selects a registered account as the wallet default.
    pub fn set_default_account(&mut self, owner: Address) -> Result<()> {
        if !self.has_account(&owner) {
            return Err(WalletError::UnknownAccount(owner));
        }
        self.default_account = owner;
        Ok(())
    }

    /// Returns the wallet's default account address.
    pub const fn default_account(&self) -> Address {
        self.default_account
    }

    /// Returns the default single-signature account public key.
    pub fn default_public_key(&self) -> Result<PublicKey> {
        match self.account(&self.default_account) {
            Some(WalletAccount::Single(signer)) => Ok(*signer.public_key()),
            Some(WalletAccount::Multisig(_)) => Err(WalletError::DefaultAccountNotSingleSigner(
                self.default_account,
            )),
            None => Err(WalletError::UnknownAccount(self.default_account)),
        }
    }

    /// Reports whether the wallet controls an account.
    pub fn has_account(&self, owner: &Address) -> bool {
        self.accounts.contains_key(owner)
    }

    /// Returns all locally controlled account addresses in deterministic order.
    pub fn account_owners(&self) -> impl Iterator<Item = Address> + '_ {
        self.accounts.keys().copied()
    }

    /// Reports whether an account controlled by this wallet is multisignature.
    pub fn is_multisig_account(&self, owner: &Address) -> bool {
        self.account(owner).is_some_and(WalletAccount::is_multisig)
    }

    /// Returns the only locally managed multisignature account, if unambiguous.
    pub fn sole_multisig_account(&self) -> Option<Address> {
        let mut candidate = None;
        for (owner, account) in self.accounts.iter() {
            if account.is_multisig() {
                if candidate.is_some() {
                    return None;
                }
                candidate = Some(*owner);
            }
        }
        candidate
    }

    pub(crate) fn account(&self, owner: &Address) -> Option<&WalletAccount> {
        self.accounts.get(owner)
    }

    /// Resolves plan authorizations against current on-chain account signer snapshots.
    pub fn prepare_signing_plan(
        &self,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
    ) -> Result<PreparedSigningPlan> {
        self.prepare_plan(plan, snapshots, |_| SignerSelection::FullThreshold)
    }

    /// Resolves an instruction-only plan without requiring the account threshold.
    ///
    /// `AnySigner` instructions intentionally allow a partial multisig
    /// authorization; the chain combines signatures from separate transactions.
    pub fn prepare_instruction_only_signing_plan(
        &self,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
    ) -> Result<PreparedSigningPlan> {
        self.prepare_plan(plan, snapshots, |_| SignerSelection::AvailableWeight)
    }

    /// Resolves a plan allowing partial signatures only for the listed AnySigner accounts.
    ///
    /// When one member is sufficient, select a single current member per AnySigner role.
    pub fn prepare_signing_plan_for_any_signers(
        &self,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
        any_signers: &[Address],
        single_member: bool,
    ) -> Result<PreparedSigningPlan> {
        self.prepare_plan(plan, snapshots, |owner| {
            if !any_signers.contains(owner) {
                SignerSelection::FullThreshold
            } else if single_member {
                SignerSelection::SingleMember
            } else {
                SignerSelection::AvailableWeight
            }
        })
    }

    fn prepare_plan(
        &self,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
        selection: impl Fn(&Address) -> SignerSelection,
    ) -> Result<PreparedSigningPlan> {
        let mut resolutions = Vec::with_capacity(plan.authorizations().len());
        for position in 0..plan.authorizations().len() {
            let owner = plan.authorizations()[position].owner;
            let account = self
                .account(&owner)
                .ok_or(WalletError::UnknownAccount(owner))?;
            let snapshot = snapshots
                .get(&owner)
                .ok_or(WalletError::MissingAccountResolution(owner))?;

            let resolution = match snapshot {
                None if account.is_multisig() => {
                    return Err(WalletError::MissingMultisigAccount(owner));
                },
                None => AuthorizationResolution::Missing,
                Some(snapshot) => AuthorizationResolution::Present(select_chain_signers(
                    owner,
                    account,
                    snapshot,
                    selection(&owner),
                )?),
            };
            resolutions.push(resolution);
        }
        Ok(PreparedSigningPlan::new(plan, resolutions))
    }

    /// Signs a transaction using the wallet's default account.
    ///
    /// This convenience method creates a signing plan that authorizes every
    /// instruction and the transaction payer.
    pub fn sign_transaction(&self, transaction: &mut Transaction) -> Result<()> {
        let instruction_indices = (0..transaction.instructions().len())
            .map(|index| {
                u8::try_from(index).map_err(|_| WalletError::InvalidInstructionIndex(u8::MAX))
            })
            .collect::<Result<Vec<_>>>()?;
        let plan = SigningPlan::new(self.default_account).authorize(
            AccountAuthorization::new(self.default_account, instruction_indices).with_payer(),
        );

        let resolutions = plan
            .authorizations()
            .iter()
            .map(|_| AuthorizationResolution::Missing)
            .collect();
        let prepared = PreparedSigningPlan::new(plan, resolutions);
        self.sign_transaction_with_plan(transaction, &prepared)
    }

    /// Signs every authorization in a validated plan without partially mutating the transaction.
    pub fn sign_transaction_with_plan(
        &self,
        transaction: &mut Transaction,
        plan: &impl SigningPlanInput,
    ) -> Result<()> {
        self.sign_with_plan(transaction, plan, plan.intent().payer(), None)
    }

    /// Signs an instruction-only plan without setting a transaction payer.
    pub fn sign_instruction_only_with_plan(
        &self,
        transaction: &mut Transaction,
        plan: &impl SigningPlanInput,
    ) -> Result<()> {
        if let Some(payer) = plan.intent().payer()
            && !plan
                .intent()
                .authorizations()
                .iter()
                .any(|authorization| authorization.owner == payer && authorization.authorize_payer)
        {
            return Err(WalletError::MissingPayerAuthorization(payer));
        }
        self.sign_with_plan(transaction, plan, None, None)
    }

    /// Signs a current member authorization for a vote-gated account, including its gas payment.
    pub fn sign_voted_transaction_with_plan(
        &self,
        transaction: &mut Transaction,
        plan: &impl SigningPlanInput,
        vote_owner: Address,
    ) -> Result<()> {
        if !self.is_multisig_account(&vote_owner) {
            return Err(WalletError::VotedTransactionRequiresMultisig(vote_owner));
        }
        if !plan.intent().authorizations().iter().any(|authorization| {
            authorization.owner == vote_owner && !authorization.instruction_indices.is_empty()
        }) {
            return Err(WalletError::EmptyAuthorization(vote_owner));
        }
        self.sign_with_plan(transaction, plan, plan.intent().payer(), Some(vote_owner))
    }

    fn sign_with_plan(
        &self,
        transaction: &mut Transaction,
        plan: &impl SigningPlanInput,
        default_payer: Option<Address>,
        vote_owner: Option<Address>,
    ) -> Result<()> {
        self.validate_signing_plan(transaction, plan.intent(), default_payer)?;

        let original_payer = transaction.payer;
        transaction.payer = default_payer;
        let ix_hashes = transaction.ix_hashes();
        let tx_hash = transaction.tx_hash_with_ix_hashes(&ix_hashes);

        let signed_accounts = (|| -> Result<Vec<_>> {
            let mut signed_accounts = Vec::with_capacity(plan.intent().authorizations().len());
            for (position, authorization) in plan.intent().authorizations().iter().enumerate() {
                static UNRESOLVED: AuthorizationResolution = AuthorizationResolution::Unresolved;
                let resolution = plan.resolutions().get(position).unwrap_or(&UNRESOLVED);
                let indices = authorization.instruction_indices.iter().copied();
                let mut auth_bit = if Some(authorization.owner) == vote_owner {
                    AccountSignature::auth_vote_ixes(indices)
                } else {
                    AccountSignature::auth_ixes(indices)
                };
                if authorization.authorize_payer {
                    auth_bit =
                        Bitmap64::from_raw(auth_bit.raw() | AccountSignature::auth_payer().raw());
                }

                let mut account_signature = AccountSignature::unsigned(auth_bit);
                let selected_hashes = AccountSignature::collect_ix_hashes(auth_bit, &ix_hashes);
                let account = self
                    .account(&authorization.owner)
                    .expect("signing plan accounts were validated");

                let message = account_signature.hash_message(
                    transaction.chain_id(),
                    &authorization.owner,
                    &tx_hash,
                    &selected_hashes,
                );

                populate_account_signature(
                    account,
                    resolution,
                    authorization.owner,
                    message.as_bytes(),
                    &mut account_signature,
                )?;
                signed_accounts.push((authorization.owner, account_signature));
            }
            Ok(signed_accounts)
        })();

        let signed_accounts = match signed_accounts {
            Ok(signed_accounts) => signed_accounts,
            Err(error) => {
                transaction.payer = original_payer;
                return Err(error);
            },
        };

        for (owner, signature) in signed_accounts {
            transaction.push_signature(owner, signature);
        }
        Ok(())
    }

    fn validate_signing_plan(
        &self,
        transaction: &Transaction,
        plan: &SigningPlan,
        default_payer: Option<Address>,
    ) -> Result<()> {
        if let Some(payer) = transaction.payer
            && default_payer != Some(payer)
        {
            return Err(WalletError::TransactionPayerMismatch(payer));
        }
        let mut default_authorized = transaction.signatures().iter().any(|(owner, signature)| {
            Some(*owner) == default_payer && signature.authorizes_payer()
        });
        let mut owners = BTreeSet::new();
        for authorization in plan.authorizations() {
            if !owners.insert(authorization.owner) {
                return Err(WalletError::DuplicateAuthorization(authorization.owner));
            }
            for &index in &authorization.instruction_indices {
                if usize::from(index) >= milon_primitives::MAX_IX_COUNT
                    || usize::from(index) >= transaction.instructions().len()
                {
                    return Err(WalletError::InvalidInstructionIndex(index));
                }
            }
            if authorization.instruction_indices.is_empty() {
                if !authorization.authorize_payer {
                    return Err(WalletError::EmptyAuthorization(authorization.owner));
                }
                if Some(authorization.owner) != default_payer {
                    return Err(WalletError::InvalidPayerAuthorization(authorization.owner));
                }
            }
            default_authorized |=
                authorization.authorize_payer && Some(authorization.owner) == default_payer;
            if transaction
                .signatures()
                .iter()
                .any(|(owner, _)| *owner == authorization.owner)
            {
                return Err(WalletError::TransactionAlreadySigned(authorization.owner));
            }
            if !self.has_account(&authorization.owner) {
                return Err(WalletError::UnknownAccount(authorization.owner));
            }
        }
        if transaction.payer != default_payer && !transaction.signatures().is_empty() {
            return Err(WalletError::SignedTransactionPayerChange);
        }
        if let Some(payer) = default_payer
            && !default_authorized
        {
            return Err(WalletError::MissingPayerAuthorization(payer));
        }
        Ok(())
    }
}

fn populate_account_signature(
    account: &WalletAccount,
    resolution: &AuthorizationResolution,
    owner: Address,
    message: &[u8],
    account_signature: &mut AccountSignature,
) -> Result<()> {
    match resolution {
        AuthorizationResolution::Unresolved => match account {
            WalletAccount::Single(signer) => {
                sign_with_public_key(signer, message, account_signature)
            },
            WalletAccount::Multisig(multisig) => {
                let signing_slots = multisig.slots_for_signing();
                account_signature.signatures = Vec::with_capacity(signing_slots.len());
                for slot in signing_slots {
                    account_signature
                        .signatures
                        .push(slot.signer().sign_message(message)?);
                    account_signature.sig_bit = account_signature.sig_bit.set(slot.index());
                }
                Ok(())
            },
        },
        AuthorizationResolution::Missing => match account {
            WalletAccount::Single(signer) => {
                sign_with_public_key(signer, message, account_signature)
            },
            WalletAccount::Multisig(_) => Err(WalletError::MissingMultisigAccount(owner)),
        },
        AuthorizationResolution::Present(signers) => {
            account_signature.signatures = Vec::with_capacity(signers.len());
            for prepared in signers {
                let signer = account
                    .signer_by_public_key(&prepared.public_key)
                    .ok_or(WalletError::UnknownAccount(owner))?;
                account_signature
                    .signatures
                    .push(signer.sign_message(message)?);
                account_signature.sig_bit = account_signature.sig_bit.set(prepared.index);
            }
            Ok(())
        },
    }
}

fn sign_with_public_key(
    signer: &LocalSigner,
    message: &[u8],
    account_signature: &mut AccountSignature,
) -> Result<()> {
    account_signature.pubkey = Some(*signer.public_key());
    account_signature
        .signatures
        .push(signer.sign_message(message)?);
    Ok(())
}

impl TryFrom<SecretKey> for LocalWallet {
    type Error = WalletError;

    fn try_from(secret_key: SecretKey) -> Result<Self> {
        Ok(Self::new(LocalSigner::try_from(secret_key)?))
    }
}

#[cfg(test)]
#[path = "wallet_tests.rs"]
mod tests;
