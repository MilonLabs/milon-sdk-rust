use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    IndexerClient, IndexerError, IndexerRequest, IndexerResponse, TransportError,
};
use serde::Deserialize;
use tower::service_fn;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Count {
    value: u64,
}

fn client_with(status: StatusCode, body: &'static [u8]) -> IndexerClient {
    IndexerClient::from_transport(service_fn(move |_request: IndexerRequest| async move {
        Ok::<_, TransportError>(IndexerResponse::new(status, Bytes::from_static(body)))
    }))
}

fn request() -> IndexerRequest {
    IndexerRequest::new(Method::GET, "blocks/overview")
}

#[tokio::test]
async fn decodes_success_envelope() {
    let client = client_with(
        StatusCode::OK,
        br#"{"code":"000000","msg":"Success","data":{"value":7}}"#,
    );

    assert_eq!(client.execute::<Count>(request()).await.unwrap(), Count {
        value: 7
    });
}

#[tokio::test]
async fn preserves_api_error_on_successful_http_status() {
    let client = client_with(
        StatusCode::OK,
        br#"{"code":"IDX:1001","msg":"bad cursor","data":null}"#,
    );

    let error = client.execute::<Count>(request()).await.unwrap_err();
    assert!(matches!(
        error,
        IndexerError::Api { status: StatusCode::OK, ref code, ref message }
            if code == "IDX:1001" && message == "bad cursor"
    ));
}

#[tokio::test]
async fn rejects_success_code_on_failed_http_status() {
    let client = client_with(
        StatusCode::INTERNAL_SERVER_ERROR,
        br#"{"code":"000000","msg":"Success","data":{"value":7}}"#,
    );

    assert!(matches!(
        client.execute::<Count>(request()).await.unwrap_err(),
        IndexerError::Protocol {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            ..
        }
    ));
}

#[tokio::test]
async fn rejects_malformed_envelopes_and_required_null() {
    let malformed = client_with(StatusCode::OK, br#"{"code":"000000""#);
    assert!(matches!(
        malformed.execute::<Count>(request()).await.unwrap_err(),
        IndexerError::Decode { .. }
    ));

    let null = client_with(
        StatusCode::OK,
        br#"{"code":"000000","msg":"Success","data":null}"#,
    );
    assert!(matches!(
        null.execute::<Count>(request()).await.unwrap_err(),
        IndexerError::Protocol {
            status: StatusCode::OK,
            ..
        }
    ));
}

#[tokio::test]
async fn rejects_missing_data_as_decode_error() {
    let client = client_with(StatusCode::OK, br#"{"code":"000000","msg":"Success"}"#);

    let error = client.execute::<Count>(request()).await.unwrap_err();
    assert!(matches!(error, IndexerError::Decode { .. }));
}

#[tokio::test]
async fn optional_execution_accepts_null() {
    let client = client_with(
        StatusCode::OK,
        br#"{"code":"000000","msg":"Success","data":null}"#,
    );

    assert_eq!(
        client.execute_optional::<Count>(request()).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn propagates_transport_failures() {
    let client = IndexerClient::from_transport(service_fn(|_request: IndexerRequest| async {
        Err::<IndexerResponse, _>(TransportError::Unavailable {
            reason: "offline".to_owned(),
        })
    }));

    assert!(matches!(
        client.execute::<Count>(request()).await.unwrap_err(),
        IndexerError::Transport(TransportError::Unavailable { ref reason }) if reason == "offline"
    ));
}
