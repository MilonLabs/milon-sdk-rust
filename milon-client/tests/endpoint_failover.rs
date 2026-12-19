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

#[tokio::test]
async fn a_five_node_scan_keeps_its_backoff_and_rotation_separate_from_queries() {
    use tokio::time::Instant;

    let queries = EndpointPool::new(vec![0, 1, 2, 3, 4]).unwrap();
    let scan = queries.independent();
    let mut attempts = Vec::new();
    let budget = Duration::from_secs(4);
    let peer = scan
        .run(budget, budget / 2, |_, node| {
            attempts.push((node, Instant::now()));
            let queries = &queries;
            async move {
                let current = queries
                    .run(budget, budget / 2, |_, peer| async move {
                        Ok::<_, Attempt<&str>>(peer)
                    })
                    .await
                    .unwrap();
                assert_eq!(current, 0);
                if node < 4 {
                    Err(Attempt::Retry("scan unavailable"))
                } else {
                    Ok(node)
                }
            }
        })
        .await
        .unwrap();
    assert_eq!(peer, 4);
    assert_eq!(
        attempts.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    for (step, pair) in attempts.windows(2).enumerate() {
        assert!(pair[1].1 - pair[0].1 >= Duration::from_millis(90 << step));
    }

    scan.disconnected(peer);
    let next = scan
        .run(budget, budget / 2, |_, peer| async move {
            Ok::<_, Attempt<&str>>(peer)
        })
        .await
        .unwrap();
    assert_eq!(next, 0);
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
        let response = if self.index < 2 {
            let status = if self.index == 0 && request.method == Method::ChainHead {
                Status::Disabled
            } else {
                Status::Unavailable
            };
            ResponsePacket::new(request.request_id, status, Bytes::new(), None)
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
        (0..3)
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
        (2, Method::ChainHead),
        (2, Method::ChainHead),
        (0, Method::BatchSubmitTx),
    ]);
}
