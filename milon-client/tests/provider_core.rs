use bytes::Bytes;
use http::StatusCode;
use milon_client::indexer::{
    HttpClient, IndexerRequest, IndexerResponse, Provider, ProviderBuilder, ProviderLayer,
    TransportError,
};
use std::sync::{Arc, Mutex};
use tower::service_fn;

#[derive(Clone)]
struct MarkerLayer {
    name: &'static str,
    order: Arc<Mutex<Vec<&'static str>>>,
}

#[derive(Clone)]
struct MarkerProvider<P> {
    inner: P,
}

impl<P> Provider for MarkerProvider<P>
where
    P: Provider,
{
    fn root(&self) -> &milon_client::indexer::RootProvider {
        self.inner.root()
    }
}

impl<P> ProviderLayer<P> for MarkerLayer
where
    P: Provider,
{
    type Provider = MarkerProvider<P>;

    fn layer(&self, inner: P) -> Self::Provider {
        self.order.lock().unwrap().push(self.name);
        MarkerProvider { inner }
    }
}

#[tokio::test]
async fn static_provider_layers_apply_inner_before_outer_and_preserve_root() {
    let order = Arc::new(Mutex::new(Vec::new()));
    let client = HttpClient::from_transport(service_fn(|_request: IndexerRequest| async {
        Ok::<_, TransportError>(IndexerResponse::new(
            StatusCode::OK,
            Bytes::from_static(br#"{"code":"000000","msg":"Success","data":7}"#),
        ))
    }));
    let provider = ProviderBuilder::new()
        .layer(MarkerLayer {
            name: "inner",
            order: Arc::clone(&order),
        })
        .layer(MarkerLayer {
            name: "outer",
            order: Arc::clone(&order),
        })
        .connect_client(client);

    assert_eq!(*order.lock().unwrap(), ["inner", "outer"]);
    let value: u64 = provider
        .root()
        .client()
        .execute(IndexerRequest::new(http::Method::GET, "health"))
        .await
        .unwrap();
    assert_eq!(value, 7);
}

#[test]
fn connect_http_rejects_invalid_origins() {
    let result = ProviderBuilder::new().connect_http("not a URL", "/v1/idx/");
    assert!(result.is_err());
}
