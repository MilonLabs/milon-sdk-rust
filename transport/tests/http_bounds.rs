use bytes::Bytes;
use milon_rpc_types::Method;
use milon_transport::{RequestPacket, TransportError, http::HttpInvokeTransport};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};
use tower::ServiceExt;
use url::Url;

async fn serve(response: &'static [u8]) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut content_length = 0;
        loop {
            let mut line = String::new();
            assert!(stream.read_line(&mut line).await.unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(length) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                content_length = length.trim().parse().unwrap();
            }
        }
        stream
            .read_exact(&mut vec![0; content_length])
            .await
            .unwrap();
        stream.get_mut().write_all(response).await.unwrap();
    });
    Url::parse(&endpoint).unwrap()
}

#[tokio::test]
async fn a_bounded_transport_does_not_follow_redirects() {
    let url = serve(b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /redirected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    let error = HttpInvokeTransport::bounded(url, 64)
        .unwrap()
        .oneshot(RequestPacket::new(1, Method::ChainHead, Bytes::new()))
        .await
        .unwrap_err();
    assert!(matches!(error, TransportError::HttpStatus {
        status: 307,
        ..
    }));
}

#[tokio::test]
async fn a_bounded_transport_rejects_oversize_chunked_bodies() {
    let url = serve(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\n1234\r\n5\r\n56789\r\n0\r\n\r\n").await;
    let error = HttpInvokeTransport::bounded(url, 8)
        .unwrap()
        .oneshot(RequestPacket::new(1, Method::ChainHead, Bytes::new()))
        .await
        .unwrap_err();
    assert!(
        matches!(error, TransportError::Custom(reason) if reason.contains("exceeded configured limit"))
    );
}
