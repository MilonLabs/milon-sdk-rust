//! RPC client errors.

use milon_rpc_types::{ApiResp, Status};
use milon_transport::TransportError;

#[derive(Debug, thiserror::Error)]
pub enum RpcClientError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error("postcard encode failed: {0}")]
    Encode(postcard::Error),
    #[error("postcard decode failed: {0}")]
    Decode(postcard::Error),
    #[error("wire status {status:?}: {failure:?}")]
    WireStatus {
        status: Status,
        failure: Option<ApiResp>,
    },
    #[error("response id mismatch: expected {expected}, actual {actual}")]
    IdMismatch { expected: u64, actual: u64 },
    #[error("rpc call already finished")]
    AlreadyFinished,
}
