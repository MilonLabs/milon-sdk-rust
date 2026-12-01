use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{IndexerError, IndexerRequest, IndexerResponse, TransportError};

#[test]
fn request_clone_preserves_wire_parts_and_shares_bytes() {
    let body = Bytes::from_static(b"request-body");
    let request = IndexerRequest::new(Method::POST, "/accounts")
        .with_query_pair("cursor", "+/=%?&#")
        .with_body(body.clone())
        .with_retryable(false);
    let cloned = request.clone();

    assert_eq!(cloned.method(), &Method::POST);
    assert_eq!(cloned.path(), "/accounts");
    assert_eq!(cloned.query_pairs(), &[("cursor".into(), "+/=%?&#".into())]);
    assert_eq!(cloned.body(), Some(&body));
    assert_eq!(
        cloned.body().map(|bytes| bytes.as_ptr()),
        Some(body.as_ptr())
    );
    assert!(!cloned.is_retryable());
}

#[test]
fn response_exposes_status_and_bytes_body() {
    let body = Bytes::from_static(br#"{"code":0}"#);
    let response = IndexerResponse::new(StatusCode::OK, body.clone());

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), &body);
    assert_eq!(response.body().as_ptr(), body.as_ptr());
}

#[test]
fn errors_preserve_transport_and_api_fields() {
    let transport = TransportError::Unavailable {
        reason: "connection refused".into(),
    };
    assert_eq!(
        transport.to_string(),
        "transport unavailable: connection refused"
    );

    let error = IndexerError::Api {
        status: StatusCode::BAD_REQUEST,
        code: "1001".into(),
        message: "bad cursor".into(),
    };
    assert_eq!(error.status(), Some(StatusCode::BAD_REQUEST));
    assert_eq!(
        error.to_string(),
        "indexer API error (400 Bad Request/1001): bad cursor"
    );
}
