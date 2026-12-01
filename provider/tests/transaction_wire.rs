use bytes::Bytes;
use milon_primitives::{ChainId, PackedInstruction, Transaction};
use milon_provider::{Provider, RootProvider};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket};
use std::future::ready;
use tower::service_fn;

const SINGLE_WIRE: &[u8] = &[0x00, 42, 0, 1, 3, 1, 2, 3, 0];
// Two transactions, each prefixed separately and carrying a distinct stamp.
const BATCH_WIRE: &[u8] = &[
    2, 0x00, 42, 0, 1, 3, 1, 2, 3, 0, 0x00, 43, 0, 1, 3, 1, 2, 3, 0,
];

fn transaction(stamp: u64) -> Transaction {
    Transaction::new_with_stamp(ChainId::new(10_010), stamp, None, vec![
        PackedInstruction::new(vec![1, 2, 3]),
    ])
}

fn provider_with_wire_contract(
    method: Method,
    expected: &'static [u8],
    response: Vec<u8>,
) -> impl Provider {
    let response = Bytes::from(response);
    let transport = service_fn(move |request: RequestPacket| {
        assert_eq!(request.method, method);
        assert_eq!(request.body.as_ref(), expected);
        ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            response.clone(),
            None,
        )))
    });
    RootProvider::new(RpcClient::builder().transport(transport, false))
}

#[tokio::test]
async fn single_transaction_rpcs_send_the_base_wire() {
    provider_with_wire_contract(Method::SubmitTx, SINGLE_WIRE, vec![7; 32])
        .submit_transaction(transaction(42))
        .await
        .unwrap();
    provider_with_wire_contract(Method::SimulateTx, SINGLE_WIRE, vec![8])
        .simulate_transaction(transaction(42))
        .await
        .unwrap();
}

#[tokio::test]
async fn batched_transaction_rpcs_prefix_each_transaction() {
    let transactions = vec![transaction(42), transaction(43)];
    let hashes = [Ok::<_, ApiFailure>([7_u8; 32]), Ok([8; 32])];
    provider_with_wire_contract(
        Method::BatchSubmitTx,
        BATCH_WIRE,
        postcard::to_allocvec(&hashes.as_slice()).unwrap(),
    )
    .batch_submit_transactions(transactions.clone())
    .await
    .unwrap();
    let receipts = [Ok::<_, ApiFailure>(vec![7_u8]), Ok(vec![8])];
    provider_with_wire_contract(
        Method::BatchSimulateTx,
        BATCH_WIRE,
        postcard::to_allocvec(&receipts.as_slice()).unwrap(),
    )
    .batch_simulate_transactions(transactions)
    .await
    .unwrap();
}

#[test]
fn transaction_json_keeps_the_unprefixed_object() {
    let json = serde_json::json!({"stamp": 42, "payer": null, "instructions": [[1, 2, 3]], "signatures": []});
    assert_eq!(serde_json::to_value(transaction(42)).unwrap(), json);

    let decoded: Transaction = serde_json::from_value(json).unwrap();
    assert_eq!(decoded.stamp(), 42);
    assert_eq!(decoded.instructions()[0].as_slice(), &[1, 2, 3]);
    assert_eq!(decoded.chain_id(), ChainId::default());
}
