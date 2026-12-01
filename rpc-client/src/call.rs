//! Lazy RPC call future.

use crate::{RpcClient, RpcClientError};
use futures_util::FutureExt;
use milon_rpc_types::{RpcDecode, RpcEncode, SdkMethod, Status};
use milon_transport::{BoxTransportFuture, RequestPacket};
use pin_project::pin_project;
use std::{
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};
use tower::ServiceExt;

type ResponseDecoder<Resp> = fn(&[u8]) -> Result<Resp, postcard::Error>;

#[pin_project]
pub struct RpcCall<Params, Resp> {
    client: RpcClient,
    method: SdkMethod,
    params: Option<Params>,
    timeout: Option<Duration>,
    #[pin]
    state: RpcCallState,
    decoder: Option<ResponseDecoder<Resp>>,
}

#[pin_project(project = RpcCallStateProj)]
enum RpcCallState {
    NotStarted,
    InFlight {
        expected_id: u64,
        #[pin]
        future: BoxTransportFuture,
    },
    Done,
}

impl<Params, Resp> RpcCall<Params, Resp> {
    pub(crate) fn new(
        client: RpcClient,
        method: SdkMethod,
        params: Params,
        timeout: Option<Duration>,
    ) -> Self {
        Self {
            client,
            method,
            params: Some(params),
            timeout,
            state: RpcCallState::NotStarted,
            decoder: None,
        }
    }

    /// Uses a custom decoder for the successful response body.
    pub fn with_response_decoder(
        mut self,
        decoder: fn(&[u8]) -> Result<Resp, postcard::Error>,
    ) -> Self {
        self.decoder = Some(decoder);
        self
    }
}

impl<Params, Resp> std::fmt::Debug for RpcCall<Params, Resp> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RpcCall")
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

impl<Params, Resp> Future for RpcCall<Params, Resp>
where
    Params: RpcEncode,
    Resp: RpcDecode,
{
    type Output = Result<Resp, RpcClientError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut this = self.project();
        loop {
            match this.state.as_mut().project() {
                RpcCallStateProj::NotStarted => {
                    let packet = match build_packet(
                        this.client,
                        *this.method,
                        this.params.take(),
                        *this.timeout,
                    ) {
                        Ok(packet) => packet,
                        Err(error) => return Poll::Ready(Err(error)),
                    };
                    let expected_id = packet.request_id;
                    let future = this.client.transport().oneshot(packet).boxed();
                    this.state.set(RpcCallState::InFlight {
                        expected_id,
                        future,
                    });
                },
                RpcCallStateProj::InFlight {
                    expected_id,
                    future,
                } => {
                    let packet = match future.poll(cx) {
                        Poll::Pending => return Poll::Pending,
                        Poll::Ready(Ok(packet)) => packet,
                        Poll::Ready(Err(error)) => {
                            this.state.set(RpcCallState::Done);
                            return Poll::Ready(Err(error.into()));
                        },
                    };
                    let result = decode_response(expected_id, &packet, *this.decoder);
                    this.state.set(RpcCallState::Done);
                    return Poll::Ready(result);
                },
                RpcCallStateProj::Done => {
                    return Poll::Ready(Err(RpcClientError::AlreadyFinished));
                },
            }
        }
    }
}

fn build_packet<Params>(
    client: &RpcClient,
    method: SdkMethod,
    params: Option<Params>,
    timeout: Option<Duration>,
) -> Result<RequestPacket, RpcClientError>
where
    Params: RpcEncode,
{
    let request_id = client.next_id();
    let body = params
        .ok_or(RpcClientError::AlreadyFinished)?
        .encode_body()
        .map_err(RpcClientError::Encode)?;
    let packet = RequestPacket::new(request_id, method.wire_method(), body);
    Ok(match timeout {
        Some(timeout) => packet.with_timeout(timeout),
        None => packet,
    })
}

fn decode_response<Resp>(
    expected_id: &u64,
    packet: &milon_transport::ResponsePacket,
    decoder: Option<ResponseDecoder<Resp>>,
) -> Result<Resp, RpcClientError>
where
    Resp: RpcDecode,
{
    if &packet.request_id != expected_id {
        return Err(RpcClientError::IdMismatch {
            expected: *expected_id,
            actual: packet.request_id,
        });
    }
    if packet.status != Status::Ok {
        return Err(RpcClientError::WireStatus {
            status: packet.status,
            failure: packet.error.clone(),
        });
    }
    match decoder {
        Some(decode) => decode(&packet.body),
        None => Resp::decode_body(&packet.body),
    }
    .map_err(RpcClientError::Decode)
}
