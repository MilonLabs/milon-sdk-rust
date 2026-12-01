//! Transport error type.

#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("transport unavailable: {0}")]
    Unavailable(String),
    #[error("request timed out")]
    Timeout,
    #[error("http status {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("wire encode failed: {0}")]
    WireEncode(postcard::Error),
    #[error("wire decode failed: {0}")]
    WireDecode(postcard::Error),
    #[error("custom transport error: {0}")]
    Custom(String),
    #[error("gRPC status {code:?}: {message}")]
    #[cfg(feature = "grpc")]
    GrpcStatus { code: tonic::Code, message: String },
    #[error("protocol version mismatch: expected {expected}, actual {actual:?}")]
    #[cfg(feature = "grpc")]
    ProtocolVersion { expected: u16, actual: Option<u16> },
    #[error("response request id mismatch: expected {expected}, actual {actual}")]
    RequestIdMismatch { expected: u64, actual: u64 },
    #[error("request exceeded {limit} bytes: got {actual}")]
    #[cfg(feature = "grpc")]
    RequestTooLarge { limit: usize, actual: usize },
    #[error("response exceeded {limit} bytes: got {actual}")]
    #[cfg(feature = "grpc")]
    ResponseTooLarge { limit: usize, actual: usize },
    #[error("submit outcome is unknown for request {request_id}: {method:?}: {cause}")]
    OutcomeUnknown {
        request_id: u64,
        method: milon_rpc_types::Method,
        cause: String,
    },
}
