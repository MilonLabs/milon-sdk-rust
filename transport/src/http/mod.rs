//! HTTP transport for Milon invoke RPC.

use crate::{RequestPacket, ResponsePacket, TransportError, decode_complete};
use bytes::Bytes;
use futures_util::{FutureExt, future::BoxFuture};
use milon_rpc_types::{InvokeRequest, InvokeResponse, MIME_POSTCARD};
use std::task::{Context, Poll};
use tower::Service;
use url::Url;

#[derive(Clone, Debug)]
pub struct HttpInvokeTransport {
    client: reqwest::Client,
    url: Url,
    max_response_bytes: Option<usize>,
}

impl HttpInvokeTransport {
    /// Creates an HTTP transport using a default `reqwest` client.
    #[inline]
    pub fn new(url: Url) -> Self {
        Self {
            client: reqwest::Client::new(),
            url,
            max_response_bytes: None,
        }
    }

    #[inline]
    /// Creates an HTTP transport with a caller-provided client.
    pub const fn with_client(client: reqwest::Client, url: Url) -> Self {
        Self {
            client,
            url,
            max_response_bytes: None,
        }
    }

    /// Builds a direct, no-redirect HTTP transport with bounded response buffering.
    pub fn bounded(url: Url, max_response_bytes: usize) -> Result<Self, TransportError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(1))
            .timeout(std::time::Duration::from_secs(2))
            .build()
            .map_err(|error| TransportError::Unavailable(error.without_url().to_string()))?;
        Ok(Self {
            client,
            url,
            max_response_bytes: Some(max_response_bytes),
        })
    }

    #[inline]
    /// Returns the endpoint used for invoke requests.
    pub const fn url(&self) -> &Url {
        &self.url
    }
}

impl Service<RequestPacket> for HttpInvokeTransport {
    type Error = TransportError;
    type Future = BoxFuture<'static, Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, packet: RequestPacket) -> Self::Future {
        let request_id = packet.request_id;
        let envelope = InvokeRequest {
            method: packet.method,
            request_id,
            body: packet.body.to_vec(),
        };
        let body = match postcard::to_allocvec(&envelope) {
            Ok(body) => body,
            Err(error) => {
                return futures_util::future::ready(Err(TransportError::WireEncode(error))).boxed();
            },
        };
        let request = self
            .client
            .post(self.url.clone())
            .header(reqwest::header::CONTENT_TYPE, MIME_POSTCARD)
            .header(reqwest::header::ACCEPT, MIME_POSTCARD)
            .body(body)
            .build();
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                return futures_util::future::ready(Err(TransportError::Unavailable(
                    error.to_string(),
                )))
                .boxed();
            },
        };
        let client = self.client.clone();
        let limit = self.max_response_bytes;
        async move {
            let mut response = client.execute(request).await.map_err(http_error)?;
            let status = response.status();
            let body = if let Some(limit) = limit {
                let mut bytes = bytes::BytesMut::new();
                while let Some(chunk) = response.chunk().await.map_err(http_error)? {
                    if bytes.len().saturating_add(chunk.len()) > limit {
                        return Err(TransportError::Custom(
                            "Milon HTTP response exceeded configured limit".into(),
                        ));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(bytes.freeze())
            } else {
                response.bytes().await
            };
            map_body(request_id, status, body)
        }
        .boxed()
    }
}

pub type HttpTransport = HttpInvokeTransport;

fn http_error(error: reqwest::Error) -> TransportError {
    TransportError::Unavailable(error.without_url().to_string())
}

fn map_body(
    request_id: u64,
    status: reqwest::StatusCode,
    body: Result<Bytes, reqwest::Error>,
) -> Result<ResponsePacket, TransportError> {
    let body = body.map_err(http_error)?;
    if !status.is_success() {
        return Err(TransportError::HttpStatus {
            status: status.as_u16(),
            body: String::from_utf8_lossy(&body).into_owned(),
        });
    }
    let response: InvokeResponse = decode_complete(&body).map_err(TransportError::WireDecode)?;
    if response.request_id != request_id {
        return Err(TransportError::RequestIdMismatch {
            expected: request_id,
            actual: response.request_id,
        });
    }
    Ok(ResponsePacket::new(
        response.request_id,
        response.status,
        Bytes::from(response.body),
        response.error,
    ))
}
