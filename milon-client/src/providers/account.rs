//! Account application provider extension.

use crate::{
    AppProviderError, decode_transaction_history_metadata, error::ClientResult, idls::account,
    providers::MethodProvider,
};
use milon_crypto::{Address, PublicKey};
use milon_primitives::{AnySigner, B256, Bitmap64, Signer, TxHash};
use milon_provider::ViewResult;
use std::future::Future;

/// Account data together with `(identity, index, weight)` signer entries.
pub type AccountSignerList = (account::Account, Vec<(account::SignerIdentity, u8, u8)>);
/// Vote metadata, the signer authorization bitmap, and whether the vote is complete.
pub type AccountVoteInfo = (account::VoteMeta, Bitmap64, bool);

/// Adds account and multisignature operations to a provider.
pub trait AccountProviderExt: MethodProvider {
    /// Creates an account owned by the provider wallet.
    fn create_account<'a>(&'a self) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            let owner_pk = self.wallet().default_public_key()?;
            self.send_wallet_method(account::Create { owner_pk }).await
        }
    }

    /// Ensures that the provider wallet has an account.
    fn ensure_account<'a>(&'a self) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            let owner_pk = self.wallet().default_public_key()?;
            self.send_wallet_method(account::EnsureAccount { owner_pk })
                .await
        }
    }

    /// Creates a multisignature account with the supplied signers, weights, and threshold.
    ///
    /// The wallet owner is not included in `signers` automatically.
    /// The owner must authorize with FN-DSA, and all initial signer keys must be FN-DSA.
    /// A classical key account cannot be upgraded into a multisignature account.
    fn create_multisig<'a>(
        &'a self,
        signers: Vec<PublicKey>,
        weights: Vec<u8>,
        threshold: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            validate_weights(signers.len(), weights.len())?;
            self.send_wallet_method(account::CreateMultisig {
                owner,
                signers,
                weights,
                threshold,
            })
            .await
        }
    }

    /// Adds one signer to the wallet owner's account.
    /// Requires current FN-DSA authorization meeting the account threshold.
    fn add_signer<'a>(
        &'a self,
        signer_pk: PublicKey,
        weight: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::AddSigner {
                owner,
                signer_pk,
                weight,
            })
            .await
        }
    }

    /// Adds multiple signers and updates the account threshold.
    /// Requires current FN-DSA authorization meeting the account threshold.
    fn add_signers<'a>(
        &'a self,
        signers: Vec<PublicKey>,
        weights: Vec<u8>,
        threshold: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            validate_weights(signers.len(), weights.len())?;
            self.send_wallet_method(account::AddSigners {
                owner,
                signers,
                weights,
                threshold,
            })
            .await
        }
    }

    /// Removes a signer by index and updates the threshold.
    fn remove_signer<'a>(
        &'a self,
        index: u8,
        threshold: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::RemoveSigner {
                owner,
                index,
                threshold,
            })
            .await
        }
    }

    /// Sets the account signature threshold.
    fn set_threshold<'a>(
        &'a self,
        threshold: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::SetThreshold { owner, threshold })
                .await
        }
    }

    /// Sets a signer's weight by index.
    fn set_signer_weight<'a>(
        &'a self,
        index: u8,
        weight: u8,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::SetSignerWeight {
                owner,
                index,
                weight,
            })
            .await
        }
    }

    /// Starts a vote for an intent on a multisignature account.
    fn vote_init<'a>(
        &'a self,
        intent_hash: B256,
        proposal: account::VoteProposal,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = AnySigner::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::VoteInit {
                owner,
                intent_hash,
                proposal,
            })
            .await
        }
    }

    /// Casts the wallet owner's vote for an intent.
    fn vote<'a>(
        &'a self,
        intent_hash: B256,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = AnySigner::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(account::Vote { owner, intent_hash })
                .await
        }
    }

    /// Loads account state for an owner address.
    fn account<'a>(
        &'a self,
        owner: Address,
    ) -> impl Future<Output = ClientResult<account::Account>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(account::GetAccount { owner }).await }
    }

    /// Loads account state for multiple owners using multicall.
    fn list_accounts<'a>(
        &'a self,
        owners: Vec<Address>,
    ) -> impl Future<Output = ClientResult<Vec<ViewResult<account::Account>>>> + Send + 'a {
        let methods = owners
            .into_iter()
            .map(|owner| account::GetAccount { owner })
            .collect();
        self.multicall2_view(methods)
    }

    /// Loads an account and its signer list.
    fn list_signers<'a>(
        &'a self,
        owner: Address,
    ) -> impl Future<Output = ClientResult<AccountSignerList>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(account::ListSigners { owner }).await }
    }

    /// Loads account signer lists for multiple owners using multicall.
    fn list_accounts_signers<'a>(
        &'a self,
        owners: Vec<Address>,
    ) -> impl Future<Output = ClientResult<Vec<ViewResult<AccountSignerList>>>> + Send + 'a {
        let methods = owners
            .into_iter()
            .map(|owner| account::ListSigners { owner })
            .collect();
        self.multicall2_view(methods)
    }

    /// Resolves the signer set required to authorize an account transaction.
    fn resolve_signers<'a>(
        &'a self,
        owner: Address,
        sig_bit: Bitmap64,
        policy: account::ResolvePolicy,
    ) -> impl Future<Output = ClientResult<Vec<account::SignerIdentity>>> + Send + 'a
    where
        Self: Sized,
    {
        async move {
            self.call_view(account::ResolveSigners {
                owner,
                sig_bit,
                policy,
            })
            .await
        }
    }

    /// Loads vote information for an intent hash.
    fn get_vote<'a>(
        &'a self,
        owner: Address,
        intent_hash: B256,
    ) -> impl Future<Output = ClientResult<AccountVoteInfo>> + Send + 'a
    where
        Self: Sized,
    {
        async move {
            self.call_view(account::GetVote { owner, intent_hash })
                .await
        }
    }

    /// Lists active votes for an account.
    fn list_active_votes<'a>(
        &'a self,
        owner: Address,
    ) -> impl Future<Output = ClientResult<Vec<AccountVoteInfo>>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(account::ListActiveVotes { owner }).await }
    }

    fn get_vote_proposal<'a>(
        &'a self,
        owner: Address,
        intent_hash: B256,
    ) -> impl Future<Output = ClientResult<account::VoteProposal>> + Send + 'a
    where
        Self: Sized,
    {
        async move {
            let info = self.get_vote(owner, intent_hash).await?;
            let tx_hash = info.0.source_tx_hash;
            let tx_res = self.get_transaction_by_hash(tx_hash).await?;
            let history = decode_transaction_history_metadata(&tx_res)?;

            for instruction in history.instructions {
                let Ok(account::Method::VoteInit {
                    intent_hash: decoded_intent_hash,
                    proposal,
                    ..
                }) = account::decode_instruction(instruction.as_slice())
                else {
                    continue;
                };

                if decoded_intent_hash == intent_hash {
                    return Ok(proposal);
                }
            }

            Err(AppProviderError::VoteProposalNotFound { tx_hash })
        }
    }
}

impl<T> AccountProviderExt for T where T: MethodProvider {}

pub(crate) fn validate_weights(signers: usize, weights: usize) -> ClientResult<()> {
    if signers == weights {
        return Ok(());
    }
    Err(AppProviderError::SignerWeightMismatch { signers, weights })
}
