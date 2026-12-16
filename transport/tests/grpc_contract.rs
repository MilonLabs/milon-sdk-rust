#![cfg(feature = "grpc")]

use http::{Request as HttpRequest, Response as HttpResponse};
use milon_rpc_types::{InvokeRequest, InvokeResponse, Method, Status};
use milon_transport::{
    RequestPacket, TransportError,
    grpc::{
        GrpcHealthClient, GrpcInvokeTransport, GrpcTransportConfig, HEALTH_PATH,
        HealthCheckRequest, HealthCheckResponse, HealthStatus, INVOKE_PATH,
        POSTCARD_CODEC_METADATA, PROTOCOL_VERSION_METADATA, PostcardCodec, RawFrame,
        RawUnaryClient,
    },
};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};
use tokio::{net::TcpListener, sync::Notify};
use tokio_stream::wrappers::TcpListenerStream;
use tonic::{
    Code as GrpcStatusCode, Request, Response, Status as GrpcStatus,
    body::Body,
    codegen::{Body as HttpBody, BoxFuture, Service, StdError},
    server::{Grpc as ServerGrpc, NamedService, UnaryService},
    transport::{Endpoint, Server},
};

#[tokio::test]
async fn public_grpc_protocol_surface_matches_current_contract() {
    assert_eq!(INVOKE_PATH, "/milon.grpc.v1.Rpc/Invoke");
    assert_eq!(HEALTH_PATH, "/milon.grpc.v1.Health/Check");
    assert_eq!(POSTCARD_CODEC_METADATA, ("x-milon-codec", "postcard"));
    assert_eq!(PROTOCOL_VERSION_METADATA, ("x-milon-protocol-version", "2"));

    let client = RawUnaryClient::new(
        Endpoint::from_static("http://127.0.0.1:1").connect_lazy(),
        1024,
    );
    assert_eq!(client.max_message_bytes(), 1024);
}

#[test]
fn grpc_transport_uses_versioned_milon_endpoint_defaults() {
    let config = GrpcTransportConfig::new("http://127.0.0.1:50051");
    assert_eq!(config.endpoint().as_str(), "http://127.0.0.1:50051/");
    assert_eq!(config.max_request_bytes(), 1024 * 1024);
    assert_eq!(config.max_response_bytes(), 64 * 1024 * 1024);
    assert_eq!(config.max_concurrent_requests(), 1024);
    assert_eq!(
        GrpcInvokeTransport::invoke_path(),
        "/milon.grpc.v1.Rpc/Invoke"
    );
}

#[tokio::test]
async fn grpc_transport_round_trip_preserves_envelope_and_metadata() {
    let observed = Arc::new(Mutex::new(Observation::default()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(FakeRpc {
                observed: Arc::clone(&observed),
                reject_submit: true,
                response_body_bytes: 0,
                delay: Duration::ZERO,
                started: None,
            })
            .add_service(FakeHealth)
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );

    let config = GrpcTransportConfig::new(format!("http://{address}"))
        .with_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01");
    let mut transport = GrpcInvokeTransport::connect(config)
        .await
        .expect("connect fake grpc server");
    let response = transport
        .call(RequestPacket::new(
            7,
            Method::ChainHead,
            bytes::Bytes::from_static(b"request-body"),
        ))
        .await
        .expect("invoke should succeed");

    assert_eq!(response.request_id, 7);
    assert_eq!(response.status, Status::Ok);
    assert_eq!(response.body, bytes::Bytes::from_static(b"response-body"));
    {
        let observed = observed.lock().expect("observation lock");
        assert_eq!(observed.path, INVOKE_PATH);
        assert!(observed.postcard_codec);
        assert!(observed.protocol_version);
        assert_eq!(observed.grpc_timeout, "10000000u");
        assert_eq!(
            observed.traceparent,
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"
        );
    }

    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn grpc_health_validates_status_and_protocol_version() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(FakeHealth)
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );

    let health = GrpcHealthClient::connect(GrpcTransportConfig::new(format!("http://{address}")))
        .await
        .expect("connect health client");
    assert_eq!(
        health.check_server().await.expect("server health"),
        HealthStatus::Serving
    );
    assert_eq!(
        health.check_rpc().await.expect("rpc health"),
        HealthStatus::Serving
    );
    let error = health
        .check_stream()
        .await
        .expect_err("wrong health protocol version must fail");
    assert!(matches!(error, TransportError::ProtocolVersion {
        expected: 1,
        actual: Some(2)
    }));

    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn grpc_transport_rejects_mismatched_ids_and_marks_submit_unknown() {
    let observed = Arc::new(Mutex::new(Observation::default()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(FakeRpc {
                observed: Arc::clone(&observed),
                reject_submit: true,
                response_body_bytes: 0,
                delay: Duration::ZERO,
                started: None,
            })
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let config = GrpcTransportConfig::new(format!("http://{address}"));
    let mut transport = GrpcInvokeTransport::connect(config)
        .await
        .expect("connect fake grpc server");

    let mismatch = transport
        .call(RequestPacket::new(
            8,
            Method::ChainHead,
            bytes::Bytes::new(),
        ))
        .await
        .expect_err("mismatched request id must fail");
    assert!(matches!(mismatch, TransportError::RequestIdMismatch {
        expected: 8,
        actual: 99
    }));

    let unknown = transport
        .call(RequestPacket::new(9, Method::SubmitTx, bytes::Bytes::new()))
        .await
        .expect_err("submit transport status must be uncertain");
    assert!(matches!(unknown, TransportError::OutcomeUnknown {
        request_id: 9,
        method: Method::SubmitTx,
        ..
    }));

    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn every_node_method_traverses_the_invoke_transport() {
    let observed = Arc::new(Mutex::new(Observation::default()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(FakeRpc {
                observed,
                reject_submit: false,
                response_body_bytes: 0,
                delay: Duration::ZERO,
                started: None,
            })
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let mut transport =
        GrpcInvokeTransport::connect(GrpcTransportConfig::new(format!("http://{address}")))
            .await
            .expect("connect fake grpc server");

    let methods = [
        Method::ChainHead,
        Method::SubmitTx,
        Method::BatchSubmitTx,
        Method::SimulateTx,
        Method::BatchSimulateTx,
        Method::View,
        Method::BatchView,
        Method::GetAccount,
        Method::BatchGetAccount,
        Method::EventsByTxHash,
        Method::BatchEventsByTxHash,
        Method::NodeCapability,
        Method::GetEpochInfo,
        Method::GetBlockByHeight,
        Method::BatchGetBlockByHeight,
        Method::GetTxByHash,
        Method::BatchGetTxByHash,
        Method::GetTxHistoryProof,
        Method::BatchGetTxHistoryProof,
        Method::GetResource,
        Method::BatchGetResource,
        Method::GetResourcePathByHash,
        Method::BatchGetResourcePathByHash,
        Method::GetAccessValue,
        Method::BatchGetAccessValue,
        Method::ValidatorLocations,
    ];
    for (request_id, method) in methods.into_iter().enumerate() {
        let response = transport
            .call(RequestPacket::new(
                request_id as u64 + 1,
                method,
                bytes::Bytes::new(),
            ))
            .await
            .expect("every node method should traverse gRPC");
        assert_eq!(response.request_id, request_id as u64 + 1);
        assert_eq!(response.status, Status::Ok);
    }

    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn oversized_grpc_response_is_rejected_before_deserialization() {
    let observed = Arc::new(Mutex::new(Observation::default()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(FakeRpc {
                observed,
                reject_submit: false,
                response_body_bytes: 128,
                delay: Duration::ZERO,
                started: None,
            })
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let config = GrpcTransportConfig::new(format!("http://{address}")).with_max_response_bytes(64);
    let mut transport = GrpcInvokeTransport::connect(config)
        .await
        .expect("connect fake grpc server");
    let error = transport
        .call(RequestPacket::new(
            1,
            Method::ChainHead,
            bytes::Bytes::new(),
        ))
        .await
        .expect_err("oversized response must fail");
    assert!(matches!(error, TransportError::GrpcStatus {
        code: GrpcStatusCode::ResourceExhausted,
        ..
    }));

    server.abort();
    let _ = server.await;
}

#[derive(Default)]
struct Observation {
    path: String,
    postcard_codec: bool,
    protocol_version: bool,
    grpc_timeout: String,
    traceparent: String,
}

#[derive(Clone)]
struct FakeRpc {
    observed: Arc<Mutex<Observation>>,
    reject_submit: bool,
    response_body_bytes: usize,
    delay: Duration,
    started: Option<Arc<Notify>>,
}

impl NamedService for FakeRpc {
    const NAME: &'static str = "milon.grpc.v1.Rpc";
}

impl<B> Service<HttpRequest<B>> for FakeRpc
where
    B: HttpBody + Send + 'static,
    B::Error: Into<StdError> + Send + 'static,
{
    type Error = Infallible;
    type Future = BoxFuture<HttpResponse<Body>, Self::Error>;
    type Response = HttpResponse<Body>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: HttpRequest<B>) -> Self::Future {
        if request.uri().path() != INVOKE_PATH {
            return Box::pin(async { Ok(GrpcStatus::unimplemented("unknown path").into_http()) });
        }
        let reject_submit = self.reject_submit;
        let response_body_bytes = self.response_body_bytes;
        let delay = self.delay;
        let started = self.started.clone();
        let observed = Arc::clone(&self.observed);
        let postcard_codec = request
            .headers()
            .get(POSTCARD_CODEC_METADATA.0)
            .and_then(|value| value.to_str().ok())
            == Some(POSTCARD_CODEC_METADATA.1);
        let protocol_version = request
            .headers()
            .get(PROTOCOL_VERSION_METADATA.0)
            .and_then(|value| value.to_str().ok())
            == Some(PROTOCOL_VERSION_METADATA.1);
        let grpc_timeout = request
            .headers()
            .get("grpc-timeout")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let traceparent = request
            .headers()
            .get("traceparent")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        {
            let mut value = observed.lock().expect("observation lock");
            value.path = request.uri().path().to_owned();
            value.postcard_codec = postcard_codec;
            value.protocol_version = protocol_version;
            value.grpc_timeout = grpc_timeout;
            value.traceparent = traceparent;
        }
        Box::pin(async move {
            let service = FakeUnary {
                reject_submit,
                response_body_bytes,
                delay,
                started,
            };
            let codec = PostcardCodec::<InvokeResponse>::default();
            Ok(ServerGrpc::new(codec).unary(service, request).await)
        })
    }
}

#[derive(Clone)]
struct FakeHealth;

impl NamedService for FakeHealth {
    const NAME: &'static str = "milon.grpc.v1.Health";
}

impl<B> Service<HttpRequest<B>> for FakeHealth
where
    B: HttpBody + Send + 'static,
    B::Error: Into<StdError> + Send + 'static,
{
    type Error = Infallible;
    type Future = BoxFuture<HttpResponse<Body>, Self::Error>;
    type Response = HttpResponse<Body>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: HttpRequest<B>) -> Self::Future {
        if request.uri().path() != HEALTH_PATH {
            return Box::pin(async { Ok(GrpcStatus::unimplemented("unknown path").into_http()) });
        }
        Box::pin(async move {
            let codec = PostcardCodec::<HealthCheckResponse>::default();
            Ok(ServerGrpc::new(codec).unary(FakeHealthUnary, request).await)
        })
    }
}

struct FakeHealthUnary;

impl UnaryService<RawFrame> for FakeHealthUnary {
    type Future = BoxFuture<Response<Self::Response>, GrpcStatus>;
    type Response = HealthCheckResponse;

    fn call(&mut self, request: Request<RawFrame>) -> Self::Future {
        Box::pin(async move {
            let request: HealthCheckRequest = postcard::from_bytes(&request.into_inner().0)
                .map_err(|error| GrpcStatus::invalid_argument(error.to_string()))?;
            Ok(Response::new(HealthCheckResponse {
                status: HealthStatus::Serving,
                protocol_version: if request.service == 2 { 2 } else { 1 },
            }))
        })
    }
}

struct FakeUnary {
    reject_submit: bool,
    response_body_bytes: usize,
    delay: Duration,
    started: Option<Arc<Notify>>,
}

impl UnaryService<RawFrame> for FakeUnary {
    type Future = BoxFuture<Response<Self::Response>, GrpcStatus>;
    type Response = InvokeResponse;

    fn call(&mut self, request: Request<RawFrame>) -> Self::Future {
        let reject_submit = self.reject_submit;
        let response_body_bytes = self.response_body_bytes;
        let delay = self.delay;
        let started = self.started.clone();
        Box::pin(async move {
            let request: InvokeRequest = postcard::from_bytes(&request.into_inner().0)
                .map_err(|error| GrpcStatus::invalid_argument(error.to_string()))?;
            if let Some(started) = started {
                started.notify_one();
            }
            if reject_submit && request.method == Method::SubmitTx {
                return Err(GrpcStatus::unavailable("response lost"));
            }
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let response_body = if response_body_bytes == 0 {
                b"response-body".to_vec()
            } else {
                vec![0; response_body_bytes]
            };
            Ok(Response::new(InvokeResponse {
                request_id: if reject_submit && request.request_id == 8 {
                    99
                } else {
                    request.request_id
                },
                status: Status::Ok,
                body: response_body,
                error: None,
            }))
        })
    }
}
