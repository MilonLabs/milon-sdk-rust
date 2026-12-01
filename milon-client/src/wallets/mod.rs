//! Provider wrapper bound to a local wallet.

use crate::{
    ClientResult,
    providers::{AccountProviderExt, call_view, submit_trans},
};
use milon_idl_core::{ViewMethod, WriteMethod};
use milon_local_wallet::{LocalWallet, SigningPlan};
use milon_primitives::{PackedInstruction, Transaction, TxHash};
use milon_provider::{Provider, ProviderError, RootProvider};
use serde::de::DeserializeOwned;
use std::sync::Arc;

mod account;
mod native_token;
mod token;

#[derive(Clone)]
pub struct WalletProvider<P> {
    provider: Arc<P>,
    wallet: LocalWallet,
}

impl<P> WalletProvider<P> {
    pub fn new(provider: Arc<P>, wallet: LocalWallet) -> Self {
        Self { provider, wallet }
    }

    pub fn from_provider(provider: P, wallet: LocalWallet) -> Self {
        Self::new(Arc::new(provider), wallet)
    }

    pub fn provider(&self) -> &P {
        self.provider.as_ref()
    }

    pub fn wallet(&self) -> &LocalWallet {
        &self.wallet
    }

    pub fn into_parts(self) -> (Arc<P>, LocalWallet) {
        (self.provider, self.wallet)
    }
}

impl<P> WalletProvider<P>
where
    P: Provider,
{
    pub async fn sign_instructions(
        &self,
        instructions: Vec<PackedInstruction>,
        plan: SigningPlan,
        stamp: u64,
    ) -> ClientResult<Transaction> {
        let chain_id = self.provider.chain_id().await?;
        let payer = plan.payer();
        let plan = self
            .provider
            .prepare_signing_plan(&self.wallet, plan)
            .await?;
        let mut transaction =
            Transaction::new_with_stamp(chain_id, stamp, Some(payer), instructions);
        self.wallet
            .sign_transaction_with_plan(&mut transaction, &plan)?;
        Ok(transaction)
    }

    pub async fn submit_transaction(
        &self,
        transaction: Transaction,
    ) -> Result<TxHash, ProviderError> {
        self.provider().submit_transaction(transaction).await
    }

    pub(super) async fn submit<M>(&self, method: M) -> ClientResult<milon_primitives::TxHash>
    where
        M: WriteMethod,
    {
        submit_trans(self.provider.as_ref(), &self.wallet, method).await
    }

    pub(super) async fn view<M>(&self, method: M) -> ClientResult<M::Output>
    where
        M: ViewMethod + Send + 'static,
        M::Output: DeserializeOwned + Send + 'static,
    {
        call_view(self.provider.as_ref(), method).await
    }
}

impl<P> Provider for WalletProvider<P>
where
    P: Provider,
{
    fn root(&self) -> &RootProvider {
        self.provider.root()
    }
}
