//! Health client for the versioned Milon postcard gRPC service.

use super::{
    GrpcTransportConfig, HEALTH_PATH, HealthCheckRequest, HealthCheckResponse, HealthService,
    HealthStatus, RawUnaryClient, append_metadata, build_endpoint, normalize_grpc_status_code,
};
use crate::{TransportError, decode_complete};
use tonic::{Request, transport::Channel};

const PROTOCOL_VERSION: u16 = 1;

/// Checks readiness of versioned Milon gRPC services.
#[derive(Clone, Debug)]
pub struct GrpcHealthClient {
    channel: Channel,
    config: GrpcTransportConfig,
}

impl GrpcHealthClient {
    /// Connects a health client to a node endpoint.
    pub async fn connect(config: GrpcTransportConfig) -> Result<Self, TransportError> {
        let channel = build_endpoint(&config)?
            .connect()
            .await
            .map_err(|error| TransportError::Unavailable(error.to_string()))?;
        Ok(Self { channel, config })
    }

    /// Checks the node process readiness.
    pub async fn check_server(&self) -> Result<HealthStatus, TransportError> {
        self.check(HealthService::Server).await
    }

    /// Checks the unary invoke service readiness.
    pub async fn check_rpc(&self) -> Result<HealthStatus, TransportError> {
        self.check(HealthService::Rpc).await
    }

    /// Checks the block stream service readiness.
    pub async fn check_stream(&self) -> Result<HealthStatus, TransportError> {
        self.check(HealthService::Stream).await
    }

    /// Checks one service's readiness and validates its protocol version.
    pub async fn check(&self, service: HealthService) -> Result<HealthStatus, TransportError> {
        let mut request = Request::new(HealthCheckRequest {
            service: service as u8,
        });
        request.set_timeout(self.config.request_timeout());
        append_metadata(&mut request, self.config.traceparent())?;
        let mut client =
            RawUnaryClient::new(self.channel.clone(), self.config.max_response_bytes());
        let raw = client
            .unary(request, HEALTH_PATH)
            .await
            .map_err(map_grpc_status)?
            .into_inner();
        if raw.0.len() > self.config.max_response_bytes() {
            return Err(TransportError::ResponseTooLarge {
                limit: self.config.max_response_bytes(),
                actual: raw.0.len(),
            });
        }
        let response: HealthCheckResponse =
            decode_complete(&raw.0).map_err(TransportError::WireDecode)?;
        if response.protocol_version != PROTOCOL_VERSION {
            return Err(TransportError::ProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: Some(response.protocol_version),
            });
        }
        Ok(response.status)
    }
}

fn map_grpc_status(status: tonic::Status) -> TransportError {
    let code = normalize_grpc_status_code(&status);
    if code == tonic::Code::DeadlineExceeded {
        TransportError::Timeout
    } else {
        TransportError::GrpcStatus {
            code,
            message: status.message().to_owned(),
        }
    }
}
