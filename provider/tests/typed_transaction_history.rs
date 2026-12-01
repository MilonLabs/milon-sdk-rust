use bytes::Bytes;
use milon_provider::{Provider, ProviderBuilder, TxIdentifierParam};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    future::{Ready, ready},
    task::{Context, Poll},
};
use tower::Service;

#[derive(Clone)]
struct HistoryTransport;

// Postcard tuple fields match the node's TxHistoryType::Base + history body.
fn history_wire(stamp: u64) -> Vec<u8> {
    postcard::to_allocvec(&(
        0_u8,
        stamp,
        None::<u8>,
        Vec::<()>::new(),
        Vec::<()>::new(),
        (
            [6_u8; 12],
            [7_u8; 32],
            1_u8,
            Vec::<()>::new(),
            Vec::<()>::new(),
            None::<u16>,
            73_u64,
        ),
    ))
    .expect("encode typed history")
}

impl Service<RequestPacket> for HistoryTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        assert_eq!(request.method, Method::BatchGetTxByHash);
        let identifiers: Vec<Vec<u8>> = postcard::from_bytes(&request.body).unwrap();
        assert_eq!(identifiers.len(), 3);
        // Each success contains a typed history directly, without a byte-vector length.
        let mut body = postcard::to_allocvec(&3_usize).unwrap();
        body.push(0); // Result::Ok
        body.extend(history_wire(0));
        body.push(1); // Result::Err
        body.extend(
            postcard::to_allocvec(&ApiFailure {
                code: Some(404),
                message: "transaction not found".to_owned(),
                data: None,
            })
            .unwrap(),
        );
        body.push(0);
        body.extend(history_wire(1_794_538_903_000));
        ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(body),
            None,
        )))
    }
}

#[tokio::test]
async fn batch_decodes_type_byte_per_history_and_preserves_errors() {
    let client = RpcClient::builder().transport(HistoryTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let histories = provider
        .batch_get_transaction_by_hash(vec![
            TxIdentifierParam::from_hash([7; 32]),
            TxIdentifierParam::from_hash([8; 32]),
            TxIdentifierParam::from_hash([9; 32]),
        ])
        .await
        .expect("decode mixed batch");

    assert_eq!(histories.len(), 3);
    let first = histories[0].as_ref().expect("first history");
    assert_eq!(first.stamp, 0);
    assert_eq!(first.receipt.gas_charged, 73);
    assert_eq!(histories[1].as_ref().unwrap_err().code, Some(404));
    let last = histories[2].as_ref().expect("last history");
    assert_eq!(last.stamp, 1_794_538_903_000);
    assert_eq!(last.receipt.gas_charged, 73);
}
