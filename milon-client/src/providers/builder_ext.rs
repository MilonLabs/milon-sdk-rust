use super::{account_resolver::RpcAccountResolver, wallet_filler::WalletFiller};
use crate::ClientResult;
use milon_idl_core::WriteMethod;
use milon_local_wallet::LocalWallet;
use milon_primitives::{AccountAuthorization, SigningPlan, TxHash};
use milon_provider::{
    FillProvider, NoTerminal, Provider, ProviderBuilder, TransactionRequest, TxFiller,
};
use std::future::Future;

/// Adds wallet-aware construction to a Milon provider builder.
pub trait MilonProviderBuilderExt {
    /// Provider type produced after attaching a wallet.
    type WalletBuilder;

    /// Attaches a local wallet filler to the builder.
    fn wallet(self, wallet: LocalWallet) -> Self::WalletBuilder;
}

impl<L, F> MilonProviderBuilderExt for ProviderBuilder<L, F, NoTerminal>
where
    F: TxFiller,
{
    type WalletBuilder = ProviderBuilder<L, F, WalletFiller<RpcAccountResolver>>;

    fn wallet(self, wallet: LocalWallet) -> Self::WalletBuilder {
        self.terminal_filler(WalletFiller::new(wallet))
    }
}

/// A provider that exposes the local wallet used to sign transactions.
pub trait WalletEnabledProvider: Provider {
    /// Returns the wallet associated with this provider.
    fn wallet(&self) -> &LocalWallet;

    /// Packs and submits a write method authorized by every local wallet account.
    ///
    /// Signers registered in wallet will sign ix=0, including default-signer.
    fn send_wallet_method<'a, M>(
        &'a self,
        method: M,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized,
        M: WriteMethod + Send + 'static,
    {
        async move {
            let default_account = self.wallet().default_account();
            let plan = self.wallet().account_owners().fold(
                SigningPlan::new(default_account),
                |plan, owner| {
                    let authorization = AccountAuthorization::new(owner, vec![0]);
                    if owner == default_account {
                        plan.authorize(authorization.with_payer())
                    } else {
                        plan.authorize(authorization)
                    }
                },
            );
            let request = TransactionRequest::from_method(method)?.with_signing_plan(plan);
            Ok(self.send_transaction(request).await?)
        }
    }
}

impl<F, R, P> WalletEnabledProvider for FillProvider<F, WalletFiller<R>, P>
where
    F: TxFiller + 'static,
    R: super::account_resolver::AccountResolver,
    P: Provider,
{
    fn wallet(&self) -> &LocalWallet {
        self.terminal().wallet()
    }
}

#[allow(dead_code)]
fn _terminal_bounds<F, R>(_: F, _: WalletFiller<R>)
where
    F: TxFiller,
    R: super::account_resolver::AccountResolver,
{
}
