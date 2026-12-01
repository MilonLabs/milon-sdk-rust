#![cfg(feature = "grpc")]

use http::{Request as HttpRequest, Response as HttpResponse};
use milon_rpc_types::{InvokeRequest, InvokeResponse, Method, Status};
use milon_transport::{
    RequestPacket,
    grpc::{GrpcInvokeTransport, GrpcTransportConfig, PostcardCodec, RawFrame},
};
use std::{
    convert::Infallible,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{net::TcpListener, sync::Notify};
use tokio_stream::wrappers::TcpListenerStream;
use tonic::{
    Request, Response, Status as GrpcStatus,
    body::Body,
    codegen::{Body as HttpBody, BoxFuture, Service, StdError},
    server::{Grpc as ServerGrpc, NamedService, UnaryService},
    transport::Server,
};
use tower::ServiceExt;

#[tokio::test]
async fn cloned_transports_share_the_concurrency_limit() {
    let started = Arc::new(Notify::new());
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake grpc server");
    let address = listener.local_addr().expect("fake grpc address");
    let server = tokio::spawn(
        Server::builder()
            .add_service(DelayedRpc {
                delay: Duration::from_millis(50),
                started: Arc::clone(&started),
            })
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let config =
        GrpcTransportConfig::new(format!("http://{address}")).with_max_concurrent_requests(1);
    let transport = GrpcInvokeTransport::connect(config)
        .await
        .expect("connect fake grpc server");
    let mut first = transport.clone();
    let mut second = transport;
    first.ready().await.expect("first call should be ready");
    let first_call = tokio::spawn(async move {
        first
            .call(RequestPacket::new(
                1,
                Method::ChainHead,
                bytes::Bytes::new(),
            ))
            .await
    });
    started.notified().await;

    assert!(
        tokio::time::timeout(Duration::from_millis(10), second.ready())
            .await
            .is_err(),
        "cloned transports must share the semaphore"
    );
    first_call
        .await
        .expect("first call task")
        .expect("first call response");
    second.ready().await.expect("second call should be ready");
    second
        .call(RequestPacket::new(
            2,
            Method::ChainHead,
            bytes::Bytes::new(),
        ))
        .await
        .expect("second call response");

    server.abort();
    let _ = server.await;
}

#[derive(Clone)]
struct DelayedRpc {
    delay: Duration,
    started: Arc<Notify>,
}

impl NamedService for DelayedRpc {
    const NAME: &'static str = "milon.grpc.v1.Rpc";
}

impl<B> Service<HttpRequest<B>> for DelayedRpc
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
        let delay = self.delay;
        let started = Arc::clone(&self.started);
        Box::pin(async move {
            let service = DelayedUnary { delay, started };
            let codec = PostcardCodec::<InvokeResponse>::default();
            Ok(ServerGrpc::new(codec).unary(service, request).await)
        })
    }
}

struct DelayedUnary {
    delay: Duration,
    started: Arc<Notify>,
}

impl UnaryService<RawFrame> for DelayedUnary {
    type Future = BoxFuture<Response<Self::Response>, GrpcStatus>;
    type Response = InvokeResponse;

    fn call(&mut self, request: Request<RawFrame>) -> Self::Future {
        let delay = self.delay;
        let started = Arc::clone(&self.started);
        Box::pin(async move {
            let request: InvokeRequest = postcard::from_bytes(&request.into_inner().0)
                .map_err(|error| GrpcStatus::invalid_argument(error.to_string()))?;
            started.notify_one();
            tokio::time::sleep(delay).await;
            Ok(Response::new(InvokeResponse {
                request_id: request.request_id,
                status: Status::Ok,
                body: Vec::new(),
                error: None,
            }))
        })
    }
}
