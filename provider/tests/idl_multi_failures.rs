use bytes::Bytes;
use futures_util::{future::Ready, task::noop_waker_ref};
use milon_idl_core::{
    Error as IdlError, Method as IdlMethod, MethodKind, Token, View, ViewOutputDecoder,
};
use milon_primitives::PackedInstruction;
use milon_provider::{
    DynMulticall, IdlProviderExt, MulticallMethod, MulticallMethods, ProviderBuilder,
};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::task::{Context, Poll};
use tower::Service;

#[derive(Clone)]
struct ViewTransport;

impl Service<RequestPacket> for ViewTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        assert_eq!(request.method, Method::BatchView);
        let instructions: Vec<PackedInstruction> =
            postcard::from_bytes(&request.body).expect("decode view instructions");
        let results = match instructions.as_slice() {
            [first, second]
                if first == &PackedInstruction::new(vec![7, 4, 0])
                    && second == &PackedInstruction::new(vec![8, 4, 0]) =>
            {
                let payload = postcard::to_allocvec(&42_u64).expect("encode token payload");
                vec![Ok(payload), Err(view_failure())]
            },
            [first, second]
                if first == &PackedInstruction::new(vec![10, 4, 0, 1])
                    && second == &PackedInstruction::new(vec![10, 4, 0, 3]) =>
            {
                let payload = postcard::to_allocvec(&11_u64).expect("encode typed payload");
                vec![Ok(payload), Err(view_failure())]
            },
            other => panic!("unexpected view instructions: {other:?}"),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(postcard::to_allocvec(&results).expect("encode view results")),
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

#[derive(Clone, Debug)]
struct UnpackableScore;

impl IdlMethod for UnpackableScore {
    type Kind = View;
    type Output = u64;

    const APP_ID: u8 = 11;
    const KIND: MethodKind = MethodKind::View;
    const NAME: &'static str = "unpackable_score";
    const OUTPUT_TYPE_TAG: Option<u64> = Some(0);

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Err(IdlError::InvalidInstructionFormat)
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
        app_id: ScoreBySlot::APP_ID,
        discriminator: 4,
        app_name: "score",
        instruction_name: ScoreBySlot::NAME,
        decode: decode_score_output,
    }
}

fn assert_public_multicall_traits<M, Methods>()
where
    M: MulticallMethod,
    Methods: MulticallMethods,
{
}

#[test]
fn multicall_rejects_when_one_instruction_fails() {
    let client = RpcClient::builder().transport(ViewTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    let mut token_call = Box::pin(provider.multicall((ScoreOfLike, FailingScore)));
    match token_call.as_mut().poll(&mut context) {
        Poll::Ready(Ok((Ok(score), Err(error)))) => {
            assert_eq!(score, 42);
            assert_eq!(error, view_failure())
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }

    let methods = vec![ScoreBySlot { slot: 1 }, ScoreBySlot { slot: 3 }];
    let mut typed_call = Box::pin(provider.typed_multicall(methods));
    match typed_call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(scores)) => assert_eq!(scores, vec![Ok(11), Err(view_failure())]),
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn dyn_multicall_builds_ordered_batch_and_decodes_tokens() {
    let client = RpcClient::builder().transport(ViewTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut request = DynMulticall::default();
    request.add(ScoreOfLike).expect("pack single view method");
    request
        .batch_add(vec![FailingScore])
        .expect("pack batch view methods");
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    let mut call = Box::pin(provider.dyn_multicall(request));
    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(results)) => {
            assert_eq!(results, vec![Ok(Token::U64(42)), Err(view_failure())]);
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}

#[test]
fn dyn_multicall_propagates_view_method_pack_failure() {
    let result = DynMulticall::default().add(UnpackableScore);

    assert!(matches!(result, Err(IdlError::InvalidInstructionFormat)));
}

#[test]
fn dyn_multicall_preserves_batch_put_order() {
    assert_public_multicall_traits::<ScoreBySlot, (ScoreBySlot,)>();

    let client = RpcClient::builder().transport(ViewTransport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let mut request = DynMulticall::default();
    request
        .batch_add(vec![ScoreBySlot { slot: 1 }, ScoreBySlot { slot: 3 }])
        .expect("pack batch view methods");
    let waker = noop_waker_ref();
    let mut context = Context::from_waker(waker);

    let mut call = Box::pin(provider.dyn_multicall(request));
    match call.as_mut().poll(&mut context) {
        Poll::Ready(Ok(results)) => {
            assert_eq!(results, vec![Ok(Token::U64(11)), Err(view_failure())]);
        },
        other => panic!("unexpected provider poll result: {other:?}"),
    }
}
