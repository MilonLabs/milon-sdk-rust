mod retry;
#[cfg(feature = "grpc")]
use milon_transport::grpc::GrpcTraceLayer;
use milon_transport::{IntoBoxTransport, RequestPacket, ResponsePacket, TransportError};
pub(crate) use retry::is_retryable_transport_error as retryable;
pub use retry::{ClientRetryPolicy, DEFAULT_RETRY_TIMES};
use std::time::Duration;
use tower::{BoxError, Service, ServiceBuilder};

/// Maximum total time allowed for one RPC request, including retries.
pub const RPC_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Wraps a transport with retry and request-timeout handling for Milon RPC.
pub fn reliable_transport<T>(transport: T) -> impl IntoBoxTransport
where
    T: Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
        + Clone
        + Send
        + Sync
        + 'static,
    T::Future: Send + 'static,
{
    reliable_transport_with_timeout(transport, RPC_REQUEST_TIMEOUT)
}

/// Wraps a transport with retry and a caller-selected request timeout.
pub fn reliable_transport_with_timeout<T>(transport: T, timeout: Duration) -> impl IntoBoxTransport
where
    T: Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
        + Clone
        + Send
        + Sync
        + 'static,
    T::Future: Send + 'static,
{
    ServiceBuilder::new()
        .map_err(box_error_to_transport_error)
        .layer(RequestTimeoutLayer::new(timeout))
        .retry(ClientRetryPolicy::default())
        .layer(RequestTimeoutLayer::new(timeout))
        .service(transport)
}

#[cfg(feature = "grpc")]
/// Wraps a gRPC transport with the timeout range configured by the transport.
pub fn reliable_grpc_transport(
    transport: milon_transport::grpc::GrpcInvokeTransport,
) -> impl IntoBoxTransport {
    let timeout = transport.config().max_request_timeout();
    let trace_layer = GrpcTraceLayer::new(transport.config().clone());
    ServiceBuilder::new()
        .map_err(box_error_to_transport_error)
        .layer(RequestTimeoutLayer::new(timeout))
        .retry(ClientRetryPolicy::default())
        .layer(trace_layer)
        .layer(RequestTimeoutLayer::new(timeout))
        .service(transport)
}

#[derive(Clone, Copy, Debug)]
struct RequestTimeoutLayer {
    timeout: Duration,
}

impl RequestTimeoutLayer {
    const fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl<S> tower::Layer<S> for RequestTimeoutLayer {
    type Service = RequestTimeout<S>;

    fn layer(&self, service: S) -> Self::Service {
        RequestTimeout {
            service,
            timeout: self.timeout,
        }
    }
}

#[derive(Clone, Debug)]
struct RequestTimeout<S> {
    service: S,
    timeout: Duration,
}

impl<S> Service<RequestPacket> for RequestTimeout<S>
where
    S: Service<RequestPacket, Response = ResponsePacket>,
    S::Error: Into<BoxError>,
    S::Future: Send + 'static,
{
    type Error = BoxError;
    type Future = futures_util::future::BoxFuture<'static, Result<ResponsePacket, BoxError>>;
    type Response = ResponsePacket;

    fn poll_ready(
        &mut self,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        self.service.poll_ready(context).map_err(Into::into)
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let request_id = request.request_id;
        let method = request.method;
        let timeout = request.timeout().unwrap_or(self.timeout);
        let future = self.service.call(request);

        Box::pin(async move {
            match tokio::time::timeout(timeout, future).await {
                Ok(result) => result.map_err(Into::into),
                Err(_) => Err(BoxError::from(local_timeout_error(request_id, method))),
            }
        })
    }
}

fn local_timeout_error(request_id: u64, method: milon_rpc_types::Method) -> TransportError {
    if method == milon_rpc_types::Method::SubmitTx {
        TransportError::OutcomeUnknown {
            request_id,
            method,
            cause: "local request deadline elapsed".to_owned(),
        }
    } else {
        TransportError::Timeout
    }
}

fn box_error_to_transport_error(error: BoxError) -> TransportError {
    if error.is::<tower::timeout::error::Elapsed>() {
        return TransportError::Timeout;
    }
    match error.downcast::<TransportError>() {
        Ok(error) => *error,
        Err(error) => TransportError::Unavailable(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::reliable_transport_with_timeout;
    use milon_rpc_types::Method;
    use milon_transport::{IntoBoxTransport, RequestPacket, ResponsePacket, TransportError};
    use std::{
        future::Future,
        pin::Pin,
        task::{Context, Poll},
        time::Duration,
    };
    use tower::{Service, ServiceExt};

    #[tokio::test]
    async fn submit_timeout_is_reported_as_outcome_unknown() {
        let mut transport =
            reliable_transport_with_timeout(SlowTransport, Duration::from_millis(5))
                .into_box_transport();
        let error = transport
            .ready()
            .await
            .expect("transport should be ready")
            .call(RequestPacket::new(
                17,
                Method::SubmitTx,
                bytes::Bytes::new(),
            ))
            .await
            .expect_err("timed out submit must be uncertain");

        assert!(matches!(error, TransportError::OutcomeUnknown {
            request_id: 17,
            method: Method::SubmitTx,
            ..
        }));
    }

    #[test]
    fn ordinary_timeout_remains_retryable_timeout() {
        assert!(matches!(
            super::local_timeout_error(18, Method::ChainHead),
            TransportError::Timeout
        ));
    }

    #[derive(Clone, Copy)]
    struct SlowTransport;

    impl Service<RequestPacket> for SlowTransport {
        type Error = TransportError;
        type Future = Pin<Box<dyn Future<Output = Result<ResponsePacket, TransportError>> + Send>>;
        type Response = ResponsePacket;

        fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _request: RequestPacket) -> Self::Future {
            Box::pin(async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                Ok(ResponsePacket::new(
                    0,
                    milon_rpc_types::Status::Ok,
                    bytes::Bytes::new(),
                    None,
                ))
            })
        }
    }
}
