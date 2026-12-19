use bytes::Bytes;
use milon_client::{
    client::{RpcClient, SdkMethod},
    endpoints::{Attempt, EndpointPool, FailoverTransport, PoolError},
    provider::{ChainHead, Provider, ProviderBuilder},
    transport::{RequestPacket, ResponsePacket, TransportError},
    types::{Method, Status},
};
use std::{
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};
use tower::{Service, ServiceExt};

#[derive(Clone)]
struct Peer {
    index: usize,
    calls: Arc<Mutex<Vec<(usize, Method)>>>,
}

#[tokio::test]
async fn expired_operations_do_not_strand_healthy_peers_behind_blackholes() {
    let pool = EndpointPool::new(vec![0, 1, 2]).unwrap();
    let budget = Duration::from_millis(400);
    let attempt = |_, node| async move {
        if node == 2 {
            Ok::<_, Attempt<&str>>(node)
        } else {
            std::future::pending().await
        }
    };
    assert!(matches!(
        pool.run(budget, budget / 2, attempt).await,
        Err(PoolError::Timeout)
    ));
    assert_eq!(pool.run(budget, budget / 2, attempt).await.unwrap(), 2);
}

impl Service<RequestPacket> for Peer {
    type Error = TransportError;
    type Future = std::future::Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        self.calls
            .lock()
            .unwrap()
            .push((self.index, request.method));
        let response = if self.index == 0 {
            ResponsePacket::new(request.request_id, Status::Unavailable, Bytes::new(), None)
        } else {
            let body = postcard::to_allocvec(&ChainHead {
                block_height: 42,
                ..Default::default()
            })
            .unwrap();
            ResponsePacket::new(request.request_id, Status::Ok, Bytes::from(body), None)
        };
        std::future::ready(Ok(response))
    }
}

#[tokio::test]
async fn rpc_client_switches_but_does_not_replay_submissions() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let peers = || {
        (0..2)
            .map(|index| Peer {
                index,
                calls: calls.clone(),
            })
            .collect()
    };
    let transport = FailoverTransport::new(peers(), Duration::from_secs(2)).unwrap();
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    assert_eq!(provider.get_chain_head().await.unwrap().block_height, 42);
    assert_eq!(provider.get_chain_head().await.unwrap().block_height, 42);
    let submit = FailoverTransport::new(peers(), Duration::from_secs(2)).unwrap();
    let result = submit
        .oneshot(RequestPacket::new(
            42,
            SdkMethod::BatchSubmitTransaction.wire_method(),
            Bytes::new(),
        ))
        .await
        .unwrap();
    assert_eq!(result.status, Status::Unavailable);
    assert_eq!(*calls.lock().unwrap(), [
        (0, Method::ChainHead),
        (1, Method::ChainHead),
        (1, Method::ChainHead),
        (0, Method::BatchSubmitTx),
    ]);
}
