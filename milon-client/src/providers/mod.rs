//! Application-level provider conveniences.

pub(crate) mod account;
/// Account signer resolution for multisignature transactions.
pub mod account_resolver;
/// Provider-builder extensions for attaching a wallet.
pub mod builder_ext;
pub(crate) mod tokens;
/// Transaction filler that signs requests with a local wallet.
pub mod wallet_filler;

use crate::ClientResult;
pub use account::{AccountProviderExt, AccountSignerList, AccountVoteInfo};
pub use account_resolver::{AccountResolver, RpcAccountResolver};
pub use builder_ext::{MilonProviderBuilderExt, WalletEnabledProvider};
use milon_idl_core::{ViewMethod, WriteMethod};
use milon_primitives::TxHash;
use milon_provider::{IdlProviderExt, Provider, TransactionRequest, ViewResult};
use serde::de::DeserializeOwned;
use std::future::Future;
pub use tokens::{
    NATIVE_TOKEN, NATIVE_TOKEN_ADDRESS, NativeTokenProviderExt, token::TokenProviderExt,
};
pub use wallet_filler::WalletFiller;

/// Provides convenience methods for submitting IDL writes and executing IDL views.
pub trait MethodProvider: Provider {
    /// Packs a write method and sends it as a transaction.
    fn send_method<'a, M>(
        &'a self,
        method: M,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized,
        M: WriteMethod + Send + 'static,
    {
        async move {
            let request = TransactionRequest::from_method(method)?;
            Ok(self.send_transaction(request).await?)
        }
    }

    // /// Packs a write method and submits it with an optional payer.
    // fn submit_method<'a, M>(
    //     &'a self,
    //     method: M,
    //     payer: Option<Address>,
    // ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    // where
    //     Self: Sized,
    //     M: WriteMethod + Send + 'static,
    // {
    //     async move {
    //         let chain_id = self.chain_id().await?;
    //         let mut transaction = Transaction::new(chain_id, vec![method.pack()?]);
    //         transaction.payer = payer;
    //         Ok(self.submit_transaction(transaction).await?)
    //     }
    // }

    /// Executes a view method and deserializes its return value.
    fn call_view<'a, M>(
        &'a self,
        method: M,
    ) -> impl Future<Output = ClientResult<M::Output>> + Send + 'a
    where
        M: ViewMethod + Send + 'static,
        M::Output: DeserializeOwned + Send + 'static,
    {
        async move { Ok(self.call(method).await?) }
    }

    /// Executes multiple view methods through the provider's multicall endpoint.
    fn multicall2_view<'a, M>(
        &'a self,
        methods: Vec<M>,
    ) -> impl Future<Output = ClientResult<Vec<ViewResult<M::Output>>>> + Send + 'a
    where
        M: ViewMethod + Send + 'static,
        M::Output: DeserializeOwned + Send + 'static,
    {
        async move { Ok(self.typed_multicall(methods).await?) }
    }
}

impl<T> MethodProvider for T where T: Provider {}
