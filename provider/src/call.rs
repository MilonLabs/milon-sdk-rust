//! Provider call future.

use crate::ProviderError;
use milon_rpc_client::{RpcCall, RpcDecode, RpcEncode};
use std::{
    marker::PhantomData,
    pin::Pin,
    task::{Context, Poll},
};

type ProviderMap<Raw, Output> = Box<dyn FnOnce(Raw) -> Result<Output, ProviderError> + Send>;

/// A provider RPC call that maps a raw response into a typed provider result.
pub struct ProviderCall<Params, Raw, Output> {
    inner: RpcCall<Params, Raw>,
    map: Option<ProviderMap<Raw, Output>>,
    _marker: PhantomData<fn() -> Output>,
}

impl<Params, Raw, Output> ProviderCall<Params, Raw, Output> {
    /// Creates a provider call from an RPC call and a response mapping function.
    pub fn new(
        inner: RpcCall<Params, Raw>,
        map: impl FnOnce(Raw) -> Result<Output, ProviderError> + Send + 'static,
    ) -> Self {
        Self {
            inner,
            map: Some(Box::new(map)),
            _marker: PhantomData,
        }
    }
}

impl<Params, Raw, Output> std::fmt::Debug for ProviderCall<Params, Raw, Output> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderCall")
            .finish_non_exhaustive()
    }
}

impl<Params, Raw, Output> Future for ProviderCall<Params, Raw, Output>
where
    Params: RpcEncode + Unpin,
    Raw: RpcDecode,
{
    type Output = Result<Output, ProviderError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let raw = match Pin::new(&mut self.inner).poll(cx) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Ok(raw)) => raw,
            Poll::Ready(Err(error)) => return Poll::Ready(Err(error.into())),
        };
        let Some(map) = self.map.take() else {
            return Poll::Ready(Err(ProviderError::AlreadyFinished));
        };
        Poll::Ready(map(raw))
    }
}
