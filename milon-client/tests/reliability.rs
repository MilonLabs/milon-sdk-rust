use http::{Method, StatusCode};
use milon_client::indexer::{
    DEFAULT_RETRY_TIMES, INDEXER_REQUEST_TIMEOUT, IndexerRequest, IndexerResponse,
    IntoBoxTransport, TransportError, reliable_transport,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::{Service, ServiceExt};

#[tokio::test]
async fn retries_transient_failures_six_total_attempts() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let service = CountingService {
        attempts: Arc::clone(&attempts),
        failure: TransportError::Unavailable {
            reason: "offline".to_owned(),
        },
    };
    let mut transport = reliable_transport(service).into_box_transport();

    let error = transport
        .ready()
        .await
        .expect("transport should become ready")
        .call(request(true))
        .await
        .expect_err("transient failures should exhaust retries");

    assert!(matches!(error, TransportError::Unavailable { .. }));
    assert_eq!(attempts.load(Ordering::SeqCst), DEFAULT_RETRY_TIMES + 1);
}

#[tokio::test]
async fn does_not_retry_non_retryable_requests_or_client_errors() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let service = CountingService {
        attempts: Arc::clone(&attempts),
        failure: TransportError::HttpStatus {
            status: StatusCode::BAD_REQUEST,
            body: "bad request".to_owned(),
        },
    };
    let mut transport = reliable_transport(service.clone()).into_box_transport();
    let _ = transport
        .ready()
        .await
        .expect("transport should become ready")
        .call(request(true))
        .await;
    assert_eq!(attempts.load(Ordering::SeqCst), 1);

    attempts.store(0, Ordering::SeqCst);
    let mut transport = reliable_transport(service).into_box_transport();
    let _ = transport
        .ready()
        .await
        .expect("transport should become ready")
        .call(request(false))
        .await;
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
}

#[test]
fn timeout_and_retry_defaults_are_explicit() {
    assert_eq!(DEFAULT_RETRY_TIMES, 5);
    assert_eq!(INDEXER_REQUEST_TIMEOUT, std::time::Duration::from_secs(10));
}

fn request(retryable: bool) -> IndexerRequest {
    IndexerRequest::new(Method::GET, "blocks").with_retryable(retryable)
}

#[derive(Clone)]
struct CountingService {
    attempts: Arc<AtomicUsize>,
    failure: TransportError,
}

impl Service<IndexerRequest> for CountingService {
    type Error = TransportError;
    type Future = std::future::Ready<Result<IndexerResponse, TransportError>>;
    type Response = IndexerResponse;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _request: IndexerRequest) -> Self::Future {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Err(self.failure.clone()))
    }
}
