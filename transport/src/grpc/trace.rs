//! Tower tracing layer for postcard-over-gRPC invoke calls.

use super::GrpcTransportConfig;
use crate::{RequestPacket, ResponsePacket, TransportError};
use futures_util::future::BoxFuture;
use std::{
    task::{Context, Poll},
    time::Instant,
};
use tower::{BoxError, Layer, Service};
use tracing::Instrument;

/// Records request identity, latency, outcome, and Milon response status for one gRPC attempt.
#[derive(Clone, Debug)]
pub struct GrpcTraceLayer {
    config: GrpcTransportConfig,
}

impl GrpcTraceLayer {
    /// Creates a gRPC trace layer using the transport configuration for request context.
    pub fn new(config: GrpcTransportConfig) -> Self {
        Self { config }
    }
}

impl<S> Layer<S> for GrpcTraceLayer {
    type Service = GrpcTraceService<S>;

    fn layer(&self, service: S) -> Self::Service {
        GrpcTraceService {
            service,
            config: self.config.clone(),
        }
    }
}

/// Service implementation used by [`GrpcTraceLayer`].
#[derive(Clone, Debug)]
pub struct GrpcTraceService<S> {
    service: S,
    config: GrpcTransportConfig,
}

impl<S> Service<RequestPacket> for GrpcTraceService<S>
where
    S: Service<RequestPacket, Response = ResponsePacket>,
    S::Error: Into<BoxError>,
    S::Future: Send + 'static,
{
    type Error = BoxError;
    type Future = BoxFuture<'static, Result<ResponsePacket, BoxError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.service.poll_ready(context).map_err(Into::into)
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let request_id = request.request_id;
        let method = request.method;
        let request_body_bytes = request.body.len();
        let timeout = self.config.request_timeout_for(method, request.timeout());
        let authority = self.config.authority();
        let span = tracing::info_span!(
            target: "milon_grpc",
            "invoke",
            request_id,
            method = ?method,
            authority = %authority,
            request_body_bytes,
            timeout_ms = timeout.as_millis() as u64,
            attempt = 1_u8,
        );
        let started = Instant::now();
        let future = self.service.call(request);

        let future = async move {
            let result = future.await.map_err(|error| error.into());
            let outcome = result
                .as_ref()
                .map(|_| "ok")
                .unwrap_or_else(|error| transport_outcome(error));
            let milon_status = result.as_ref().ok().map(|response| response.status);
            let grpc_code = result.as_ref().err().and_then(grpc_code);
            tracing::debug!(
                target: "milon_grpc",
                outcome,
                milon_status = ?milon_status,
                grpc_code = ?grpc_code,
                latency_ms = started.elapsed().as_secs_f64() * 1000.0,
                "Milon invoke completed",
            );
            result
        };

        Box::pin(future.instrument(span))
    }
}

fn transport_outcome(error: &BoxError) -> &'static str {
    if error.is::<tower::timeout::error::Elapsed>() {
        return "timeout";
    }
    match error.downcast_ref::<TransportError>() {
        Some(TransportError::Timeout) => "timeout",
        Some(TransportError::OutcomeUnknown { .. }) => "outcome_unknown",
        Some(TransportError::GrpcStatus { .. }) => "grpc_error",
        Some(TransportError::RequestIdMismatch { .. }) => "protocol_error",
        _ => "transport_error",
    }
}

fn grpc_code(error: &BoxError) -> Option<tonic::Code> {
    error
        .downcast_ref::<TransportError>()
        .and_then(|error| match error {
            TransportError::GrpcStatus { code, .. } => Some(*code),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::GrpcTraceLayer;
    use crate::{RequestPacket, ResponsePacket, TransportError};
    use bytes::Bytes;
    use milon_rpc_types::{Method, Status};
    use std::{
        future,
        task::{Context, Poll},
    };
    use tower::{Layer, Service, ServiceExt};

    #[tokio::test]
    async fn forwards_successful_response() {
        let service =
            GrpcTraceLayer::new(super::GrpcTransportConfig::new("http://127.0.0.1:50051"))
                .layer(FakeService { fail: false });
        let response = service
            .oneshot(RequestPacket::new(7, Method::ChainHead, Bytes::new()))
            .await
            .expect("trace layer should preserve successful responses");

        assert_eq!(response.request_id, 7);
        assert_eq!(response.status, Status::Ok);
    }

    #[tokio::test]
    async fn forwards_transport_errors_as_box_errors() {
        let service =
            GrpcTraceLayer::new(super::GrpcTransportConfig::new("http://127.0.0.1:50051"))
                .layer(FakeService { fail: true });
        let error = service
            .oneshot(RequestPacket::new(8, Method::ChainHead, Bytes::new()))
            .await
            .expect_err("trace layer should preserve transport errors");

        assert!(matches!(
            error.downcast_ref::<TransportError>(),
            Some(TransportError::Unavailable(message)) if message == "node unavailable"
        ));
    }

    #[derive(Clone, Copy)]
    struct FakeService {
        fail: bool,
    }

    impl Service<RequestPacket> for FakeService {
        type Error = TransportError;
        type Future = future::Ready<Result<ResponsePacket, TransportError>>;
        type Response = ResponsePacket;

        fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, request: RequestPacket) -> Self::Future {
            if self.fail {
                future::ready(Err(TransportError::Unavailable(
                    "node unavailable".to_owned(),
                )))
            } else {
                future::ready(Ok(ResponsePacket::new(
                    request.request_id,
                    Status::Ok,
                    Bytes::new(),
                    None,
                )))
            }
        }
    }
}
