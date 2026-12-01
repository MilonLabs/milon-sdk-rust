use bytes::Bytes;
use futures_util::future::Ready;
use milon_primitives::{ChainHead, ChainId, TxHash};
use milon_provider::{Provider, ProviderBuilder};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::Service;

#[derive(Clone)]
struct CountingChainHeadTransport {
    calls: Arc<AtomicUsize>,
}

impl Service<RequestPacket> for CountingChainHeadTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        assert_eq!(request.method, Method::ChainHead);
        self.calls.fetch_add(1, Ordering::SeqCst);
        let chain_head = ChainHead {
            chain_id: ChainId::new(900_000_001),
            block_height: 8,
            block_hash: TxHash::new([7; 32]),
            timestamp_msecs: 456,
            genesis_hash: [9; 32].into(),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(postcard::to_allocvec(&chain_head).expect("encode chain head")),
            None,
        )))
    }
}

#[tokio::test]
async fn chain_id_is_cached_across_provider_clones() {
    let calls = Arc::new(AtomicUsize::new(0));
    let client = RpcClient::builder().transport(
        CountingChainHeadTransport {
            calls: Arc::clone(&calls),
        },
        false,
    );
    let provider = ProviderBuilder::new().connect_client(client);
    let clone = provider.clone();

    let first = provider.chain_id().await.expect("load chain id");
    let second = clone.chain_id().await.expect("reuse chain id");

    assert_eq!(first, ChainId::new(900_000_001));
    assert_eq!(second, ChainId::new(900_000_001));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn chain_id_cache_is_scoped_to_root_provider_connection() {
    let first_calls = Arc::new(AtomicUsize::new(0));
    let second_calls = Arc::new(AtomicUsize::new(0));
    let first = ProviderBuilder::new().connect_client(RpcClient::builder().transport(
        CountingChainHeadTransport {
            calls: Arc::clone(&first_calls),
        },
        false,
    ));
    let second = ProviderBuilder::new().connect_client(RpcClient::builder().transport(
        CountingChainHeadTransport {
            calls: Arc::clone(&second_calls),
        },
        false,
    ));

    first.chain_id().await.expect("first provider chain id");
    second.chain_id().await.expect("second provider chain id");
    first
        .chain_id()
        .await
        .expect("first provider cached chain id");
    second
        .chain_id()
        .await
        .expect("second provider cached chain id");

    assert_eq!(first_calls.load(Ordering::SeqCst), 1);
    assert_eq!(second_calls.load(Ordering::SeqCst), 1);
}
