//! Optional postcard-over-gRPC invoke transport.

use crate::{RequestPacket, ResponsePacket, TransportError, decode_complete};
use milon_rpc_types::{InvokeRequest, InvokeResponse, Method};
use std::{
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tonic::{
    Request,
    transport::{Channel, ClientTlsConfig, Endpoint},
};

mod codec;
mod config;
mod health;
mod trace;
mod unary;

pub mod protocol;

pub use codec::{PostcardCodec, RawFrame};
pub use config::{DEFAULT_REQUEST_TIMEOUT, GrpcTransportConfig};
pub use health::GrpcHealthClient;
pub use protocol::{
    HEALTH_PATH, INVOKE_PATH, POSTCARD_CODEC_METADATA, PROTOCOL_VERSION_METADATA, STREAM_PATH,
    health::{HealthCheckRequest, HealthCheckResponse, HealthService, HealthStatus},
};
pub use trace::{GrpcTraceLayer, GrpcTraceService};
pub use unary::RawUnaryClient;

/// Tower transport for the versioned Milon unary invoke service.
pub struct GrpcInvokeTransport {
    channel: Channel,
    config: GrpcTransportConfig,
    concurrency: Arc<Semaphore>,
    ready_permit: Option<OwnedSemaphorePermit>,
    ready_future: Mutex<
        Option<
            futures_util::future::BoxFuture<
                'static,
                Result<OwnedSemaphorePermit, tokio::sync::AcquireError>,
            >,
        >,
    >,
    ready_started: Option<Instant>,
    ready_wait: Option<Duration>,
}

impl GrpcInvokeTransport {
    /// Builds a transport without requiring the node to be online at startup.
    pub fn connect_lazy(config: GrpcTransportConfig) -> Result<Self, TransportError> {
        let channel = build_endpoint(&config)?.connect_lazy();
        Ok(Self::from_channel(channel, config))
    }

    /// Connects to a Milon gRPC endpoint.
    pub async fn connect(config: GrpcTransportConfig) -> Result<Self, TransportError> {
        let channel = build_endpoint(&config)?
            .connect()
            .await
            .map_err(|error| TransportError::Unavailable(error.to_string()))?;
        Ok(Self::from_channel(channel, config))
    }

    /// Creates a transport from an already connected tonic channel.
    pub fn from_channel(channel: Channel, config: GrpcTransportConfig) -> Self {
        let concurrency = Arc::new(Semaphore::new(config.max_concurrent_requests().max(1)));
        Self {
            channel,
            config,
            concurrency,
            ready_permit: None,
            ready_future: Mutex::new(None),
            ready_started: None,
            ready_wait: None,
        }
    }

    /// Returns the canonical invoke path.
    pub const fn invoke_path() -> &'static str {
        INVOKE_PATH
    }

    /// Returns the transport configuration.
    pub const fn config(&self) -> &GrpcTransportConfig {
        &self.config
    }

    /// Reuse the same HTTP/2 connection for an additional gRPC service on this peer.
    pub fn channel(&self) -> Channel {
        self.channel.clone()
    }
}

impl Clone for GrpcInvokeTransport {
    fn clone(&self) -> Self {
        Self {
            channel: self.channel.clone(),
            config: self.config.clone(),
            concurrency: Arc::clone(&self.concurrency),
            ready_permit: None,
            ready_future: Mutex::new(None),
            ready_started: None,
            ready_wait: None,
        }
    }
}

impl std::fmt::Debug for GrpcInvokeTransport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GrpcInvokeTransport")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl tower::Service<RequestPacket> for GrpcInvokeTransport {
    type Error = TransportError;
    type Future = futures_util::future::BoxFuture<'static, Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        if self.ready_permit.is_some() {
            return Poll::Ready(Ok(()));
        }
        let mut ready_future = self
            .ready_future
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if ready_future.is_none() {
            let semaphore = Arc::clone(&self.concurrency);
            self.ready_started = Some(Instant::now());
            *ready_future = Some(Box::pin(async move { semaphore.acquire_owned().await }));
        }
        let Some(future) = ready_future.as_mut() else {
            return Poll::Ready(Err(TransportError::Unavailable(
                "gRPC readiness future was not initialized".to_owned(),
            )));
        };
        match future.as_mut().poll(context) {
            Poll::Ready(Ok(permit)) => {
                ready_future.take();
                self.ready_permit = Some(permit);
                self.ready_wait = self.ready_started.take().map(|started| started.elapsed());
                Poll::Ready(Ok(()))
            },
            Poll::Ready(Err(error)) => {
                ready_future.take();
                self.ready_started = None;
                Poll::Ready(Err(TransportError::Unavailable(error.to_string())))
            },
            Poll::Pending => Poll::Pending,
        }
    }

    fn call(&mut self, packet: RequestPacket) -> Self::Future {
        let ready_permit = self.ready_permit.take();
        match self.ready_future.lock() {
            Ok(mut ready_future) => {
                ready_future.take();
            },
            Err(poisoned) => {
                poisoned.into_inner().take();
            },
        }
        self.ready_started = None;
        let ready_wait = self.ready_wait.take();
        let request_id = packet.request_id;
        let method = packet.method;
        let call_timeout = packet.timeout();
        let max_request_bytes = self.config.max_request_bytes();
        let envelope = InvokeRequest {
            method,
            request_id,
            body: packet.body.to_vec(),
        };
        let encoded_request = match postcard::to_allocvec(&envelope) {
            Ok(encoded) => encoded,
            Err(error) => {
                return Box::pin(futures_util::future::ready(Err(
                    TransportError::WireEncode(error),
                )));
            },
        };
        if encoded_request.len() > max_request_bytes {
            return Box::pin(futures_util::future::ready(Err(
                TransportError::RequestTooLarge {
                    limit: max_request_bytes,
                    actual: encoded_request.len(),
                },
            )));
        }
        let timeout = self.config.request_timeout_for(method, call_timeout);
        let max_response_bytes = self.config.max_response_bytes();
        let traceparent = self.config.traceparent().map(str::to_owned);
        let channel = self.channel.clone();
        let concurrency = Arc::clone(&self.concurrency);

        let future = async move {
            let queue_wait = ready_wait;
            let _permit = match ready_permit {
                Some(permit) => permit,
                None => concurrency.try_acquire_owned().map_err(|error| {
                    TransportError::Unavailable(format!("gRPC transport is not ready: {error}"))
                })?,
            };
            tracing::debug!(
                target: "milon_grpc",
                queue_wait_ms = queue_wait.map_or(0, |wait| wait.as_millis() as u64),
                "gRPC invoke admitted",
            );
            let mut request = Request::new(envelope);
            request.set_timeout(timeout);
            append_metadata(&mut request, traceparent.as_deref())?;
            let mut client = RawUnaryClient::new(channel, max_response_bytes);
            let raw = client
                .unary(request, INVOKE_PATH)
                .await
                .map_err(|status| map_grpc_status(method, request_id, status))?
                .into_inner();
            let response_bytes = raw.0.len();
            tracing::debug!(target: "milon_grpc", response_bytes, "gRPC invoke response received");
            if response_bytes > max_response_bytes {
                return Err(TransportError::ResponseTooLarge {
                    limit: max_response_bytes,
                    actual: response_bytes,
                });
            }
            let response: InvokeResponse =
                decode_complete(&raw.0).map_err(TransportError::WireDecode)?;
            if response.request_id != request_id {
                return Err(TransportError::RequestIdMismatch {
                    expected: request_id,
                    actual: response.request_id,
                });
            }
            Ok(ResponsePacket::new(
                response.request_id,
                response.status,
                response.body.into(),
                response.error,
            ))
        };

        Box::pin(future)
    }
}

pub(crate) fn build_endpoint(config: &GrpcTransportConfig) -> Result<Endpoint, TransportError> {
    if !matches!(config.endpoint().scheme(), "http" | "https") {
        return Err(TransportError::Unavailable(format!(
            "unsupported gRPC endpoint scheme: {}",
            config.endpoint().scheme()
        )));
    }
    let mut endpoint = Endpoint::from_shared(config.endpoint().to_string())
        .map_err(|error| TransportError::Unavailable(error.to_string()))?
        .connect_timeout(config.connect_timeout())
        .tcp_nodelay(config.tcp_nodelay());
    if let Some(interval) = config.http2_keep_alive_interval() {
        endpoint = endpoint.http2_keep_alive_interval(interval);
    }
    if config.endpoint().scheme() == "https" {
        let domain = config
            .tls_domain()
            .map(str::to_owned)
            .or_else(|| config.endpoint().host_str().map(str::to_owned))
            .ok_or_else(|| TransportError::Unavailable("TLS endpoint has no domain".to_owned()))?;
        let mut tls = ClientTlsConfig::new().domain_name(domain);
        if let Some(certificate) = config.tls_ca() {
            tls = tls.ca_certificate(tonic::transport::Certificate::from_pem(certificate));
        } else {
            tls = tls.with_enabled_roots();
        }
        endpoint = endpoint
            .tls_config(tls)
            .map_err(|error| TransportError::Unavailable(error.to_string()))?;
    }
    Ok(endpoint)
}

pub(crate) fn append_metadata<T>(
    request: &mut Request<T>,
    traceparent: Option<&str>,
) -> Result<(), TransportError> {
    let codec = tonic::metadata::MetadataValue::try_from(POSTCARD_CODEC_METADATA.1)
        .map_err(|error| TransportError::Custom(error.to_string()))?;
    let version = tonic::metadata::MetadataValue::try_from(PROTOCOL_VERSION_METADATA.1)
        .map_err(|error| TransportError::Custom(error.to_string()))?;
    request
        .metadata_mut()
        .insert(POSTCARD_CODEC_METADATA.0, codec);
    request
        .metadata_mut()
        .insert(PROTOCOL_VERSION_METADATA.0, version);
    if let Some(traceparent) = traceparent {
        let traceparent = tonic::metadata::MetadataValue::try_from(traceparent)
            .map_err(|error| TransportError::Custom(error.to_string()))?;
        request.metadata_mut().insert("traceparent", traceparent);
    }
    Ok(())
}

fn map_grpc_status(method: Method, request_id: u64, status: tonic::Status) -> TransportError {
    if method == Method::SubmitTx
        && matches!(
            status.code(),
            tonic::Code::Cancelled
                | tonic::Code::Unknown
                | tonic::Code::DeadlineExceeded
                | tonic::Code::Internal
                | tonic::Code::Unavailable
                | tonic::Code::DataLoss
        )
    {
        return TransportError::OutcomeUnknown {
            request_id,
            method,
            cause: status.to_string(),
        };
    }
    let code = normalize_grpc_status_code(&status);
    if code == tonic::Code::DeadlineExceeded {
        return TransportError::Timeout;
    }
    TransportError::GrpcStatus {
        code,
        message: status.message().to_owned(),
    }
}

pub(crate) fn normalize_grpc_status_code(status: &tonic::Status) -> tonic::Code {
    if status.code() == tonic::Code::OutOfRange
        && status
            .message()
            .contains("decoded message length too large")
    {
        tonic::Code::ResourceExhausted
    } else {
        status.code()
    }
}

#[cfg(test)]
mod tests {
    use super::{GrpcInvokeTransport, GrpcTransportConfig, build_endpoint, map_grpc_status};
    use crate::{RequestPacket, TransportError, decode_complete};
    use milon_rpc_types::{InvokeResponse, Method, Status};
    use tonic::transport::Endpoint;
    use tower::Service;

    #[tokio::test]
    async fn oversized_request_is_rejected_before_connecting() {
        let channel = Endpoint::from_static("http://127.0.0.1:1").connect_lazy();
        let config = GrpcTransportConfig::new("http://127.0.0.1:1").with_max_request_bytes(5);
        let mut transport = GrpcInvokeTransport::from_channel(channel, config);
        let error = transport
            .call(RequestPacket::new(
                9,
                Method::ChainHead,
                bytes::Bytes::from_static(b"123"),
            ))
            .await
            .expect_err("oversized request should fail locally");

        assert!(matches!(error, TransportError::RequestTooLarge {
            limit: 5,
            actual: 6
        }));
    }

    #[test]
    fn https_endpoint_accepts_explicit_tls_options() {
        let config = GrpcTransportConfig::new("https://node.example:50051")
            .with_tls_ca(b"test-ca".to_vec())
            .with_tls_domain("node.example")
            .with_max_concurrent_requests(3);

        assert!(build_endpoint(&config).is_ok());
        assert_eq!(config.max_concurrent_requests(), 3);
    }

    #[test]
    fn unsupported_endpoint_scheme_is_rejected_explicitly() {
        let error = build_endpoint(&GrpcTransportConfig::new("ftp://node.example:50051"))
            .expect_err("only http and https endpoints are supported");

        assert!(matches!(error, TransportError::Unavailable(message) if message.contains("ftp")));
    }

    #[test]
    fn submit_status_is_outcome_unknown_only_for_ambiguous_failures() {
        let unknown = map_grpc_status(
            Method::SubmitTx,
            42,
            tonic::Status::unavailable("connection lost"),
        );
        assert!(matches!(unknown, TransportError::OutcomeUnknown {
            request_id: 42,
            method: Method::SubmitTx,
            ..
        }));

        let rejected = map_grpc_status(
            Method::SubmitTx,
            42,
            tonic::Status::invalid_argument("bad transaction"),
        );
        assert!(matches!(rejected, TransportError::GrpcStatus {
            code: tonic::Code::InvalidArgument,
            ..
        }));
    }

    #[test]
    fn invoke_response_decoder_rejects_trailing_frame_bytes() {
        let response = InvokeResponse {
            request_id: 7,
            status: Status::Ok,
            body: Vec::new(),
            error: None,
        };
        let mut encoded = postcard::to_allocvec(&response).expect("encode response");
        encoded.push(0xFF);

        let error = decode_complete::<InvokeResponse>(&encoded)
            .expect_err("trailing bytes must be rejected");

        assert_eq!(error, postcard::Error::SerdeDeCustom);
    }

    #[test]
    fn invoke_response_decoder_rejects_malformed_frame() {
        let error = decode_complete::<InvokeResponse>(&[0xFF])
            .expect_err("malformed postcard must be rejected");

        assert_eq!(error, postcard::Error::DeserializeUnexpectedEnd);
    }
}
