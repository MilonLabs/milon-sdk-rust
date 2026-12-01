//! Tests the RpcClient postcard request and response pipeline.

use bytes::Bytes;
use futures_util::{future::Ready, task::noop_waker_ref};
use milon_primitives::{ChainHead, ChainId, TxHash};
use milon_rpc_client::{RpcClient, SdkMethod};
use milon_rpc_types::{Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};
use tower::Service;

#[derive(Clone, Debug, Default)]
struct CapturingTransport {
    seen: Arc<Mutex<Vec<RequestPacket>>>,
}

impl CapturingTransport {
    fn seen(&self) -> Arc<Mutex<Vec<RequestPacket>>> {
        self.seen.clone()
    }
}

impl Service<RequestPacket> for CapturingTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        self.seen
            .lock()
            .expect("seen mutex poisoned")
            .push(request.clone());
        let chain_head = ChainHead {
            chain_id: ChainId::new(900_000_001),
            block_height: 7,
            block_hash: TxHash::new([9; 32]),
            timestamp_msecs: 123,
            genesis_hash: [9; 32].into(),
        };
        let body = postcard::to_allocvec(&chain_head).expect("encode chain head");
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(body),
            None,
        )))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Params {
    value: u64,
}

#[test]
fn rpc_client_encodes_postcard_packet_and_decodes_wire_body() {
    let transport = CapturingTransport::default();
    let seen = transport.seen();
    let client = RpcClient::builder().transport(transport, false);

    let mut call = client.request::<_, ChainHead>(SdkMethod::ChainHead, Params { value: 42 });
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);
    let chain_head = match Pin::new(&mut call).poll(&mut context) {
        Poll::Ready(Ok(chain_head)) => chain_head,
        other => panic!("unexpected poll result: {other:?}"),
    };

    assert_eq!(chain_head.chain_id, ChainId::new(900_000_001));
    let packets = seen.lock().expect("seen mutex poisoned");
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].request_id, 1);
    assert_eq!(packets[0].method, Method::ChainHead);
    let params: Params = postcard::from_bytes(&packets[0].body).expect("decode params");
    assert_eq!(params, Params { value: 42 });
}

#[test]
fn rpc_client_attaches_per_call_timeout_to_request_packet() {
    let transport = CapturingTransport::default();
    let seen = transport.seen();
    let client = RpcClient::builder().transport(transport, false);

    let mut call = client.request_with_timeout::<_, ChainHead>(
        SdkMethod::ChainHead,
        Params { value: 42 },
        Duration::from_secs(3),
    );
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);
    assert!(matches!(
        Pin::new(&mut call).poll(&mut context),
        Poll::Ready(Ok(_))
    ));

    let packets = seen.lock().expect("seen mutex poisoned");
    assert_eq!(packets[0].timeout(), Some(Duration::from_secs(3)));
}
