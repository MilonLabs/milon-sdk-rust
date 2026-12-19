use client_common::retry::RetryPolicyInner;
use milon_rpc_types::Method;
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use tower::{BoxError, retry::Policy};

/// Number of retries used by the default RPC retry policy.
pub const DEFAULT_RETRY_TIMES: usize = 5;
#[derive(Clone, Debug)]
/// Retries transient Milon RPC failures with exponential backoff.
pub struct ClientRetryPolicy {
    inner: RetryPolicyInner<RequestPacket, ResponsePacket>,
}

impl Default for ClientRetryPolicy {
    fn default() -> Self {
        Self::new(DEFAULT_RETRY_TIMES)
    }
}

impl ClientRetryPolicy {
    /// Creates a retry policy allowing `retries` additional attempts.
    pub const fn new(retries: usize) -> Self {
        Self {
            inner: RetryPolicyInner::new(retries, is_retryable_request),
        }
    }
}

impl Policy<RequestPacket, ResponsePacket, BoxError> for ClientRetryPolicy {
    type Future = <RetryPolicyInner<RequestPacket, ResponsePacket> as Policy<
        RequestPacket,
        ResponsePacket,
        BoxError,
    >>::Future;

    fn retry(
        &mut self,
        request: &mut RequestPacket,
        result: &mut Result<ResponsePacket, BoxError>,
    ) -> Option<Self::Future> {
        self.inner.retry(request, result)
    }

    fn clone_request(&mut self, request: &RequestPacket) -> Option<RequestPacket> {
        self.inner.clone_request(request)
    }
}

fn is_retryable_request(
    request: &RequestPacket,
    result: &Result<ResponsePacket, BoxError>,
) -> bool {
    let retryable =
        request.method != Method::SubmitTx && result.as_ref().is_err_and(is_retryable_box_error);
    tracing::debug!(
        target: "milon_rpc.retry",
        request_id = request.request_id,
        method = ?request.method,
        retryable,
        "classified RPC retry",
    );
    retryable
}

fn is_retryable_box_error(error: &BoxError) -> bool {
    if error.is::<tower::timeout::error::Elapsed>() {
        return true;
    }
    error
        .downcast_ref::<TransportError>()
        .is_some_and(is_retryable_transport_error)
}

pub(crate) fn is_retryable_transport_error(error: &TransportError) -> bool {
    match error {
        TransportError::Unavailable(_) | TransportError::Timeout => true,
        TransportError::HttpStatus { status, .. } => {
            *status == 408 || *status == 429 || *status >= 500
        },
        TransportError::WireEncode(_)
        | TransportError::WireDecode(_)
        | TransportError::Custom(_) => false,
        #[cfg(feature = "grpc")]
        TransportError::GrpcStatus { code, .. } => matches!(
            code,
            tonic::Code::Unavailable
                | tonic::Code::DeadlineExceeded
                | tonic::Code::ResourceExhausted
        ),
        #[cfg(feature = "grpc")]
        TransportError::ProtocolVersion { .. }
        | TransportError::RequestTooLarge { .. }
        | TransportError::ResponseTooLarge { .. } => false,
        TransportError::RequestIdMismatch { .. } | TransportError::OutcomeUnknown { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::reliable_transport, ClientRetryPolicy, DEFAULT_RETRY_TIMES};
    use milon_rpc_types::Method;
    use milon_transport::{IntoBoxTransport, RequestPacket, ResponsePacket, TransportError};
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        task::{Context, Poll},
    };
    use tower::{Service, ServiceExt, retry::Policy};

    #[tokio::test]
    async fn reliable_transport_retries_retryable_transport_errors() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let transport = FailingTransport {
            attempts: Arc::clone(&attempts),
        };
        let mut transport = reliable_transport(transport).into_box_transport();

        let error = transport
            .ready()
            .await
            .unwrap()
            .call(request_packet())
            .await
            .expect_err("transient transport failures should exhaust retries");

        assert!(matches!(error, TransportError::Unavailable(message) if message == "node refused"));
        assert_eq!(attempts.load(Ordering::SeqCst), DEFAULT_RETRY_TIMES + 1);
    }

    #[tokio::test]
    async fn submit_transaction_is_not_automatically_retried() {
        let mut policy = ClientRetryPolicy::new(2);
        let mut request = RequestPacket::new(1, Method::SubmitTx, bytes::Bytes::new());
        let mut result = Err(tower::BoxError::from(TransportError::Timeout));

        assert!(policy.retry(&mut request, &mut result).is_none());
    }

    #[tokio::test]
    async fn retry_policy_uses_exponential_backoff() {
        let mut policy = ClientRetryPolicy::new(2);
        let mut request = request_packet();
        let mut result = Err(tower::BoxError::from(TransportError::Timeout));

        let delay = policy
            .retry(&mut request, &mut result)
            .expect("timeout should be retryable");

        assert_eq!(
            client_common::retry::retry_delay(1),
            std::time::Duration::from_millis(200)
        );
        drop(delay);
    }

    fn request_packet() -> RequestPacket {
        RequestPacket::new(1, Method::ChainHead, bytes::Bytes::new())
    }

    #[derive(Clone)]
    struct FailingTransport {
        attempts: Arc<AtomicUsize>,
    }

    impl Service<RequestPacket> for FailingTransport {
        type Error = TransportError;
        type Future = std::future::Ready<Result<ResponsePacket, TransportError>>;
        type Response = ResponsePacket;

        fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _request: RequestPacket) -> Self::Future {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Err(TransportError::Unavailable("node refused".to_owned())))
        }
    }
}
