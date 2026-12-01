//! RPC client builder.

use crate::RpcClient;
use milon_transport::IntoBoxTransport;
use tower::{
    Layer, ServiceBuilder,
    layer::util::{Identity, Stack},
};

#[derive(Debug)]
pub struct ClientBuilder<L = Identity> {
    layers: ServiceBuilder<L>,
}

impl Default for ClientBuilder<Identity> {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientBuilder<Identity> {
    /// Creates an empty RPC client builder.
    #[inline]
    pub fn new() -> Self {
        Self {
            layers: ServiceBuilder::new(),
        }
    }
}

impl<L> ClientBuilder<L> {
    /// Adds a Tower layer around the transport.
    #[inline]
    pub fn layer<M>(self, layer: M) -> ClientBuilder<Stack<M, L>> {
        ClientBuilder {
            layers: self.layers.layer(layer),
        }
    }

    /// Installs the transport and builds an RPC client.
    pub fn transport<T>(self, transport: T, is_local: bool) -> RpcClient
    where
        L: Layer<T>,
        L::Service: IntoBoxTransport,
    {
        RpcClient::from_transport(self.layers.service(transport), is_local)
    }
}
