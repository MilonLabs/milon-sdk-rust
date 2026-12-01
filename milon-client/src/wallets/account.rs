//! Wallet-bound account provider conveniences.

use crate::{
    ClientResult,
    idls::account,
    providers::{AccountSignerList, AccountVoteInfo, account::validate_weights},
    wallets::WalletProvider,
};
use milon_crypto::PublicKey;
use milon_primitives::{AnySigner, B256, Bitmap64, Bytes, Signer, TxHash};
use milon_provider::Provider;

impl<P> WalletProvider<P>
where
    P: Provider,
{
    pub async fn create_account(&self) -> ClientResult<TxHash> {
        self.submit(account::Create {
            owner_pk: self.wallet().default_public_key()?,
        })
        .await
    }

    pub async fn ensure_account(&self) -> ClientResult<TxHash> {
        self.submit(account::EnsureAccount {
            owner_pk: self.wallet().default_public_key()?,
        })
        .await
    }

    pub async fn create_multisig(
        &self,
        signers: Vec<PublicKey>,
        weights: Bytes,
        threshold: u8,
    ) -> ClientResult<TxHash> {
        validate_weights(signers.len(), weights.len())?;
        let owner = Signer::new(self.wallet.default_account());

        self.submit(account::CreateMultisig {
            owner,
            signers,
            weights,
            threshold,
        })
        .await
    }

    pub async fn add_signer(&self, signer_pk: PublicKey, weight: u8) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(account::AddSigner {
            owner,
            signer_pk,
            weight,
        })
        .await
    }

    pub async fn add_signers(
        &self,
        signers: Vec<PublicKey>,
        weights: Bytes,
        threshold: u8,
    ) -> ClientResult<TxHash> {
        validate_weights(signers.len(), weights.len())?;
        let owner = Signer::new(self.wallet.default_account());
        self.submit(account::AddSigners {
            owner,
            signers,
            weights,
            threshold,
        })
        .await
    }

    pub async fn remove_signer(&self, index: u8, threshold: u8) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(account::RemoveSigner {
            owner,
            index,
            threshold,
        })
        .await
    }

    pub async fn set_threshold(&self, threshold: u8) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(account::SetThreshold { owner, threshold })
            .await
    }

    pub async fn set_signer_weight(&self, index: u8, weight: u8) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(account::SetSignerWeight {
            owner,
            index,
            weight,
        })
        .await
    }

    pub async fn vote_init(
        &self,
        intent_hash: B256,
        proposal: account::VoteProposal,
    ) -> ClientResult<TxHash> {
        let owner = AnySigner::new(self.wallet.default_account());
        self.submit(account::VoteInit {
            owner,
            intent_hash,
            proposal,
        })
        .await
    }

    pub async fn vote(&self, intent_hash: B256) -> ClientResult<TxHash> {
        let owner = AnySigner::new(self.wallet.default_account());
        self.submit(account::Vote { owner, intent_hash }).await
    }

    pub async fn account(&self) -> ClientResult<account::Account> {
        let owner = self.wallet.default_account();
        self.view(account::GetAccount { owner }).await
    }

    pub async fn list_signers(&self) -> ClientResult<AccountSignerList> {
        let owner = self.wallet.default_account();
        self.view(account::ListSigners { owner }).await
    }

    pub async fn resolve_signers(
        &self,
        sig_bit: Bitmap64,
        policy: account::ResolvePolicy,
    ) -> ClientResult<Vec<account::SignerIdentity>> {
        let owner = self.wallet.default_account();
        self.view(account::ResolveSigners {
            owner,
            sig_bit,
            policy,
        })
        .await
    }

    pub async fn vote_info(&self, intent_hash: B256) -> ClientResult<AccountVoteInfo> {
        let owner = self.wallet.default_account();
        self.view(account::GetVote { owner, intent_hash }).await
    }

    pub async fn list_active_votes(&self) -> ClientResult<Vec<AccountVoteInfo>> {
        let owner = self.wallet.default_account();
        self.view(account::ListActiveVotes { owner }).await
    }
}
