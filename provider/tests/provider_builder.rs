use bytes::Bytes;
use futures_util::{future::Ready, task::noop_waker_ref};
use milon_crypto::{Address, signature::SignatureBytesFnDsa512};
use milon_idl_core::{Method as IdlMethod, MethodKind, Token, View, ViewOutputDecoder};
use milon_primitives::{
    AccountSignerView, AccountView, B256, Block, ChainHead, ChainId, EventsByTxHashResponse,
    PackedInstruction, ResourceHash, SignerIdentity, TxHash, TxSignature,
};
use milon_provider::{IdlProviderExt, Provider, ProviderBuilder};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use serde::Serialize;
use std::{
    task::{Context, Poll},
    time::Duration,
};
use tower::{Layer, Service, ServiceBuilder};

#[derive(Clone)]
struct StaticTransport;

fn keyless_account_view(address: Address) -> AccountView {
    AccountView {
        address,
        threshold: 1,
        signers: vec![AccountSignerView {
            index: 4,
            weight: 1,
            identity: SignerIdentity::Keyless {
                address_seed: [7; 32],
            },
        }],
    }
}

#[derive(Serialize)]
struct WireTxHistory {
    history_type: u8,
    stamp: u64,
    payer: Option<u8>,
    signatures: Vec<TxSignature>,
    instructions: Vec<PackedInstruction>,
    receipt: WireTxReceipt,
}

#[derive(Serialize)]
struct WireTxReceipt {
    tx_id: [u8; 12],
    tx_hash: [u8; 32],
    state: u8,
    access: Vec<()>,
    events: Vec<()>,
    error: Option<u16>,
    gas_charged: u64,
}

impl Service<RequestPacket> for StaticTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let bytes = match request.method {
            Method::ChainHead => {
                let chain_head = ChainHead {
                    chain_id: ChainId::new(900_000_001),
                    block_height: 8,
                    block_hash: TxHash::new([7; 32]),
                    timestamp_msecs: 456,
                    genesis_hash: [9; 32].into(),
                };
                postcard::to_allocvec(&chain_head).expect("encode chain head")
            },
            Method::GetAccount => {
                let address: Address = postcard::from_bytes(&request.body).expect("decode address");
                let view = keyless_account_view(address);
                postcard::to_allocvec(&view).expect("encode account view")
            },
            Method::BatchGetAccount => {
                let addresses: Vec<Address> = postcard::from_bytes(&request.body).unwrap();
                let results = vec![
                    Ok(keyless_account_view(addresses[0])),
                    Err(ApiFailure {
                        code: None,
                        message: "account not found".to_owned(),
                        data: None,
                    }),
                ];
                postcard::to_allocvec(&results).unwrap()
            },
            Method::EventsByTxHash => {
                postcard::to_allocvec(&EventsByTxHashResponse { events: Vec::new() })
                    .expect("encode events")
            },
            Method::GetResource => {
                let resource_hash: ResourceHash =
                    postcard::from_bytes(&request.body).expect("decode resource hash");
                assert_eq!(resource_hash, ResourceHash::new([3_u8; 18]));
                vec![9_u8, 8, 7]
            },
            Method::GetBlockByHeight => {
                let height: u64 = postcard::from_bytes(&request.body).expect("decode block height");
                assert_eq!(height, 8);
                let block = Block {
                    number: height,
                    epoch: 9,
                    slot: 10,
                    hash: TxHash::new([8_u8; 32]),
                    prev_hash: TxHash::new([7_u8; 32]),
                    timestamp: 456,
                    state_hash: B256::new([3_u8; 32]),
                    tx_root: TxHash::new([6_u8; 32]),
                    tx_count: 0,
                };
                postcard::to_allocvec(&block).expect("encode block")
            },
            Method::GetTxByHash => {
                let tx_hash: Vec<u8> =
                    postcard::from_bytes(&request.body).expect("decode transaction hash");
                assert_eq!(tx_hash, vec![7_u8; 32]);
                let view = WireTxHistory {
                    history_type: 0,
                    stamp: 42,
                    payer: None,
                    signatures: Vec::new(),
                    instructions: Vec::new(),
                    receipt: WireTxReceipt {
                        tx_id: [6_u8; 12],
                        tx_hash: [7_u8; 32],
                        state: 1,
                        access: Vec::new(),
                        events: Vec::new(),
                        error: None,
                        gas_charged: 0,
                    },
                };
                postcard::to_allocvec(&view).expect("encode transaction history")
            },
            Method::View => {
                let instruction: PackedInstruction =
                    postcard::from_bytes(&request.body).expect("decode single view instruction");
                if instruction == PackedInstruction::new(vec![8, 4, 0]) {
                    return futures_util::future::ready(Ok(ResponsePacket::new(
                        request.request_id,
                        Status::Failed,
                        Bytes::new(),
                        Some(view_failure()),
                    )));
                }
                assert_eq!(instruction, PackedInstruction::new(vec![7, 4, 0]));
                postcard::to_allocvec(&42_u64).expect("encode view payload")
            },
            Method::BatchView => {
                let instructions: Vec<PackedInstruction> =
                    postcard::from_bytes(&request.body).expect("decode batch view instructions");
                let result = match instructions.as_slice() {
                    [first, second]
                        if first == &PackedInstruction::new(vec![7, 4, 0])
                            && second == &PackedInstruction::new(vec![9, 4, 0]) =>
                    {
                        let first_payload =
                            postcard::to_allocvec(&42_u64).expect("encode first view payload");
                        let second_payload =
                            postcard::to_allocvec(&99_u64).expect("encode second view payload");
                        let results: Vec<Result<Vec<u8>, ApiFailure>> =
                            vec![Ok(first_payload), Ok(second_payload)];
                        return futures_util::future::ready(Ok(ResponsePacket::new(
                            request.request_id,
                            Status::Ok,
                            Bytes::from(
                                postcard::to_allocvec(&results).expect("encode view results"),
                            ),
                            None,
                        )));
                    },
                    [first, second]
                        if first == &PackedInstruction::new(vec![10, 4, 0, 1])
                            && second == &PackedInstruction::new(vec![10, 4, 0, 2]) =>
                    {
                        let first_payload =
                            postcard::to_allocvec(&11_u64).expect("encode first typed payload");
                        let second_payload =
                            postcard::to_allocvec(&22_u64).expect("encode second typed payload");
                        let results: Vec<Result<Vec<u8>, ApiFailure>> =
                            vec![Ok(first_payload), Ok(second_payload)];
                        return futures_util::future::ready(Ok(ResponsePacket::new(
                            request.request_id,
                            Status::Ok,
                            Bytes::from(
                                postcard::to_allocvec(&results).expect("encode view results"),
                            ),
                            None,
                        )));
                    },
                    other => panic!("unexpected view instructions: {other:?}"),
                };
                let results: Vec<Result<Vec<u8>, ApiFailure>> = vec![result];
                postcard::to_allocvec(&results).expect("encode view results")
            },
            other => panic!("unexpected method: {other:?}"),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(bytes),
            None,
        )))
    }
}

fn view_failure() -> ApiFailure {
    ApiFailure {
        code: Some(17),
        message: "view rejected".to_string(),
        data: Some(vec![1, 2, 3]),
    }
}

#[derive(Clone, Debug)]
struct ScoreOfLike;

impl IdlMethod for ScoreOfLike {
    type Kind = View;
    type Output = u64;

    const APP_ID: u8 = 7;
    const KIND: MethodKind = MethodKind::View;
    const NAME: &'static str = "score_of_like";
    const OUTPUT_TYPE_TAG: Option<u64> = Some(0);

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(PackedInstruction::new(vec![Self::APP_ID, 4, 0]))
    }
}

#[derive(Clone, Debug)]
struct ScoreOfReply;

impl IdlMethod for ScoreOfReply {
    type Kind = View;
    type Output = u64;

    const APP_ID: u8 = 9;
    const KIND: MethodKind = MethodKind::View;
    const NAME: &'static str = "score_of_reply";
    const OUTPUT_TYPE_TAG: Option<u64> = Some(0);

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(PackedInstruction::new(vec![Self::APP_ID, 4, 0]))
    }
}

#[derive(Clone, Debug)]
struct ScoreBySlot {
    slot: u8,
}

impl IdlMethod for ScoreBySlot {
    type Kind = View;
    type Output = u64;

    const APP_ID: u8 = 10;
    const KIND: MethodKind = MethodKind::View;
    const NAME: &'static str = "score_by_slot";
    const OUTPUT_TYPE_TAG: Option<u64> = Some(0);

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(PackedInstruction::new(vec![Self::APP_ID, 4, 0, self.slot]))
    }
}

fn decode_score_output(bytes: &[u8]) -> milon_idl_core::Result<Token> {
    let score = postcard::from_bytes(bytes)?;
    Ok(Token::U64(score))
}

milon_idl_core::__private::inventory::submit! {
    ViewOutputDecoder {
        app_id: ScoreOfLike::APP_ID,
        discriminator: 4,
        app_name: "score",
        instruction_name: ScoreOfLike::NAME,
        decode: decode_score_output,
    }
}

milon_idl_core::__private::inventory::submit! {
    ViewOutputDecoder {
        app_id: ScoreOfReply::APP_ID,
        discriminator: 4,
        app_name: "score",
        instruction_name: ScoreOfReply::NAME,
        decode: decode_score_output,
    }
}

#[derive(Clone, Debug)]
struct FailingScore;

impl IdlMethod for FailingScore {
    type Kind = View;
    type Output = u64;

    const APP_ID: u8 = 8;
    const KIND: MethodKind = MethodKind::View;
    const NAME: &'static str = "failing_score";
    const OUTPUT_TYPE_TAG: Option<u64> = Some(0);

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(PackedInstruction::new(vec![Self::APP_ID, 4, 0]))
    }
}

#[derive(Clone, Copy, Debug)]
struct PassLayer;

impl<S> Layer<S> for PassLayer {
    type Service = S;

    fn layer(&self, inner: S) -> Self::Service {
        inner
    }
}

#[test]
fn provider_accepts_tower_enriched_transport() {
    let _timeout_shape = Duration::from_secs(10);
    let transport = ServiceBuilder::new()
        .layer(PassLayer)
        .service(StaticTransport);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.get_chain_id());
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(chain_id)) => assert_eq!(chain_id, ChainId::new(900_000_001)),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_get_account_decodes_account_view() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let address = Address::from_bytes(&[3u8; 20]).expect("address");
    let mut call = Box::pin(provider.get_account(address));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(view)) => {
            assert_eq!(view, keyless_account_view(address));
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[tokio::test]
async fn batch_get_account_preserves_signer_identities_and_item_errors() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let address = Address::from_bytes(&[3; 20]).unwrap();
    let missing = Address::from_bytes(&[4; 20]).unwrap();
    let results = provider
        .batch_get_account(vec![address, missing])
        .await
        .unwrap();
    assert_eq!(results[0], Ok(keyless_account_view(address)));
    assert_eq!(
        results[1].as_ref().unwrap_err().message,
        "account not found"
    );
}

#[test]
fn provider_events_by_tx_hash_decodes_response() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.events_by_tx_hash(TxHash::new([7u8; 32])));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(response)) => assert!(response.events.is_empty()),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_get_resource_returns_raw_value() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.get_resource(ResourceHash::new([3_u8; 18])));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(resource)) => assert_eq!(resource, vec![9_u8, 8, 7]),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_get_block_by_height_decodes_block() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.get_block_by_height(8));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(block)) => {
            assert_eq!(block.number, 8);
            assert_eq!(block.hash, TxHash::new([8_u8; 32]));
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_get_transaction_by_hash_decodes_history() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.get_transaction_by_hash(TxHash::new([7_u8; 32])));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(history_bytes)) => {
            assert!(!history_bytes.is_empty());
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_idl_view_decodes_result() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.call(ScoreOfLike));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(score)) => assert_eq!(score, 42),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_idl_multi_call_decodes_each_result() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.multicall((ScoreOfLike, ScoreOfReply)));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(scores)) => assert_eq!(scores, (Ok(42), Ok(99))),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_idl_multi_call2_decodes_same_output_type_results() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let methods = vec![ScoreBySlot { slot: 1 }, ScoreBySlot { slot: 2 }];
    let mut call = Box::pin(provider.typed_multicall(methods));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(scores)) => assert_eq!(scores, vec![Ok(11), Ok(22)]),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn provider_idl_view_reports_per_instruction_failure() {
    let client = RpcClient::builder().transport(StaticTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut call = Box::pin(provider.call(FailingScore));
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    match call.as_mut().poll(&mut context) {
        Poll::Ready(Err(error)) => {
            assert!(error.to_string().contains("view rejected"));
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}
