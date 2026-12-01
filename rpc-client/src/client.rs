//! RPC client handle.

use crate::{ClientBuilder, RpcCall};
use milon_rpc_types::{NoParams, RpcDecode, RpcEncode, SdkMethod};
use milon_transport::{BoxTransport, IntoBoxTransport};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tower::layer::util::Identity;

#[derive(Clone)]
pub struct RpcClient {
    inner: Arc<RpcClientInner>,
}

pub(crate) struct RpcClientInner {
    pub(crate) transport: Mutex<BoxTransport>,
    pub(crate) is_local: bool,
    pub(crate) next_id: AtomicU64,
}

impl std::fmt::Debug for RpcClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RpcClient")
            .field("is_local", &self.inner.is_local)
            .finish_non_exhaustive()
    }
}

impl RpcClient {
    /// Creates a builder for configuring an RPC client.
    #[inline]
    pub fn builder() -> ClientBuilder<Identity> {
        ClientBuilder::new()
    }

    /// Creates a client from a transport and records whether it targets a local node.
    pub fn from_transport(transport: impl IntoBoxTransport, is_local: bool) -> Self {
        Self {
            inner: Arc::new(RpcClientInner {
                transport: Mutex::new(transport.into_box_transport()),
                is_local,
                next_id: AtomicU64::new(1),
            }),
        }
    }

    #[inline]
    /// Returns whether this client targets a local node.
    pub fn is_local(&self) -> bool {
        self.inner.is_local
    }

    #[inline]
    pub(crate) fn next_id(&self) -> u64 {
        self.inner.next_id.fetch_add(1, Ordering::Relaxed)
    }

    #[inline]
    pub(crate) fn transport(&self) -> BoxTransport {
        self.inner
            .transport
            .lock()
            .expect("rpc transport mutex poisoned")
            .clone()
    }

    /// Starts an encoded RPC request.
    pub fn request<Params, Resp>(&self, method: SdkMethod, params: Params) -> RpcCall<Params, Resp>
    where
        Params: RpcEncode,
        Resp: RpcDecode,
    {
        RpcCall::new(self.clone(), method, params, None)
    }

    /// Starts an encoded RPC request with a per-call timeout.
    pub fn request_with_timeout<Params, Resp>(
        &self,
        method: SdkMethod,
        params: Params,
        timeout: Duration,
    ) -> RpcCall<Params, Resp>
    where
        Params: RpcEncode,
        Resp: RpcDecode,
    {
        RpcCall::new(self.clone(), method, params, Some(timeout))
    }

    /// Starts an RPC request without parameters.
    pub fn request_noparams<Resp>(&self, method: SdkMethod) -> RpcCall<NoParams, Resp>
    where
        Resp: RpcDecode,
    {
        self.request(method, NoParams)
    }

    /// Starts a parameterless RPC request with a per-call timeout.
    pub fn request_noparams_with_timeout<Resp>(
        &self,
        method: SdkMethod,
        timeout: Duration,
    ) -> RpcCall<NoParams, Resp>
    where
        Resp: RpcDecode,
    {
        self.request_with_timeout(method, NoParams, timeout)
    }
}
