use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{HttpClient, IndexerRequest, IndexerResponse, TransportError};
use serde::Deserialize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::{Layer, Service, service_fn};

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Count {
    value: u64,
}

#[derive(Clone)]
struct CountingLayer {
    name: &'static str,
    calls: Arc<AtomicUsize>,
    order: Arc<Mutex<Vec<&'static str>>>,
}

impl CountingLayer {
    fn new(
        name: &'static str,
        calls: Arc<AtomicUsize>,
        order: Arc<Mutex<Vec<&'static str>>>,
    ) -> Self {
        Self { name, calls, order }
    }
}

#[derive(Clone)]
struct CountingService<S> {
    inner: S,
    name: &'static str,
    calls: Arc<AtomicUsize>,
    order: Arc<Mutex<Vec<&'static str>>>,
}

impl<S> Layer<S> for CountingLayer {
    type Service = CountingService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CountingService {
            inner,
            name: self.name,
            calls: Arc::clone(&self.calls),
            order: Arc::clone(&self.order),
        }
    }
}

impl<S> Service<IndexerRequest> for CountingService<S>
where
    S: Service<IndexerRequest, Response = IndexerResponse, Error = TransportError>,
{
    type Error = TransportError;
    type Future = S::Future;
    type Response = IndexerResponse;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: IndexerRequest) -> Self::Future {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.order
            .lock()
            .expect("order mutex should not be poisoned")
            .push(self.name);
        self.inner.call(request)
    }
}

fn request() -> IndexerRequest {
    IndexerRequest::new(Method::GET, "blocks/overview")
}

#[tokio::test]
async fn builder_applies_each_layer_and_preserves_service_builder_order() {
    let first_calls = Arc::new(AtomicUsize::new(0));
    let second_calls = Arc::new(AtomicUsize::new(0));
    let order = Arc::new(Mutex::new(Vec::new()));
    let first = CountingLayer::new("first", Arc::clone(&first_calls), Arc::clone(&order));
    let second = CountingLayer::new("second", Arc::clone(&second_calls), Arc::clone(&order));
    let client = HttpClient::builder()
        .layer(first)
        .layer(second)
        .transport(service_fn(|_request: IndexerRequest| async {
            Ok::<_, TransportError>(IndexerResponse::new(
                StatusCode::OK,
                Bytes::from_static(br#"{"code":"000000","msg":"Success","data":{"value":7}}"#),
            ))
        }));

    assert_eq!(client.execute::<Count>(request()).await.unwrap(), Count {
        value: 7
    });
    assert_eq!(first_calls.load(Ordering::SeqCst), 1);
    assert_eq!(second_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        *order.lock().expect("order mutex should not be poisoned"),
        ["first", "second"]
    );
}
