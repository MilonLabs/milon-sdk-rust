use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    BoxTransport, HttpTransport, IndexerRequest, IndexerResponse, IntoBoxTransport, TransportError,
};
use reqwest::Client;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tower::{Service, service_fn};
use url::Url;

#[tokio::test]
async fn custom_service_can_be_boxed() {
    let service = service_fn(|request: IndexerRequest| async move {
        assert_eq!(request.path(), "custom");
        Ok::<_, TransportError>(IndexerResponse::new(StatusCode::NO_CONTENT, Bytes::new()))
    });
    let mut boxed: BoxTransport = service.into_box_transport();

    let response = boxed
        .call(IndexerRequest::new(Method::GET, "custom"))
        .await
        .expect("boxed service should respond");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[test]
fn constructor_rejects_non_origin_urls() {
    for url in [
        "ftp://example.com",
        "http://user@example.com",
        "http://example.com/api",
        "http://example.com?cursor=1",
        "http://example.com/#fragment",
    ] {
        assert!(
            HttpTransport::new(Url::parse(url).expect("test URL"), "/v1/idx/").is_err(),
            "{url}"
        );
    }
}

#[test]
fn caller_supplied_client_constructor_is_usable() {
    let client = Client::builder()
        .user_agent("milon-client-indexer-test")
        .build()
        .expect("custom client should build");
    let transport = HttpTransport::with_client(
        client,
        Url::parse("https://example.com").expect("test URL"),
        "/v1/idx/",
    );
    assert!(transport.is_ok());
    assert!(
        HttpTransport::with_client(
            Client::new(),
            Url::parse("https://example.com/api").expect("test URL"),
            "/v1/idx/"
        )
        .is_err()
    );
}

#[tokio::test]
async fn sends_prefixed_request_and_preserves_bytes() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener should bind");
    let address = listener.local_addr().expect("listener should have address");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("request should arrive");
        let mut request = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let read = stream.read(&mut buffer).await.expect("request should read");
            request.extend_from_slice(&buffer[..read]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let headers_end = request
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("request should contain headers")
            + 4;
        let header_text = String::from_utf8_lossy(&request[..headers_end]).into_owned();
        assert!(header_text.lines().any(|line| {
            line.split_once(':').is_some_and(|(name, value)| {
                name.eq_ignore_ascii_case("accept") && value.trim() == "application/json"
            })
        }));
        assert!(header_text.lines().any(|line| {
            line.split_once(':').is_some_and(|(name, value)| {
                name.eq_ignore_ascii_case("content-type") && value.trim() == "application/json"
            })
        }));
        let content_length = header_text
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, length)| length.trim().parse::<usize>().ok())
            .unwrap_or_default();
        while request.len() < headers_end + content_length {
            let read = stream
                .read(&mut buffer)
                .await
                .expect("request body should read");
            request.extend_from_slice(&buffer[..read]);
        }

        let body = &request[headers_end..headers_end + content_length];
        assert_eq!(body, b"request body");
        let request_line = header_text.lines().next().expect("request line");
        assert_eq!(
            request_line,
            "POST /v1/idx/blocks?cursor=a%2Bb%3D%3D HTTP/1.1"
        );

        let response_body = b"\x00\xffresponse";
        let response = format!(
            "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            response_body.len()
        );
        stream
            .write_all(response.as_bytes())
            .await
            .expect("response headers should write");
        stream
            .write_all(response_body)
            .await
            .expect("response body should write");
    });

    let transport = HttpTransport::new(
        Url::parse(&format!("http://{address}")).expect("server URL should parse"),
        "/v1/idx/",
    )
    .expect("origin URL should be accepted");
    let mut transport = transport;
    let request = IndexerRequest::new(Method::POST, "blocks")
        .with_query_pair("cursor", "a+b==")
        .with_body(Bytes::from_static(b"request body"));
    let response = transport
        .call(request)
        .await
        .expect("request should succeed");
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(response.body().as_ref(), b"\x00\xffresponse");
    server.await.expect("server should finish");
}

#[tokio::test]
async fn rejects_paths_that_escape_the_indexer_api_root() {
    let mut transport = HttpTransport::new(
        Url::parse("https://example.com").expect("test URL should parse"),
        "/v1/idx/",
    )
    .expect("origin URL should be accepted");
    for path in [
        "../health",
        "blocks/../health",
        "blocks?x=1",
        "blocks#x",
        "%2e%2e/health",
        "blocks/%2E%2E/health",
        "https://other.example/health",
    ] {
        let result = transport.call(IndexerRequest::new(Method::GET, path)).await;
        assert!(
            matches!(result, Err(TransportError::InvalidRequest { .. })),
            "path should be rejected: {path}"
        );
    }
}
