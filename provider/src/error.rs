//! Provider error type.

use milon_rpc_client::RpcClientError;
use std::error::Error;

#[derive(Debug, thiserror::Error)]
/// Errors returned while building, executing, or decoding provider calls.
pub enum ProviderError {
    #[error(transparent)]
    Rpc(#[from] RpcClientError),
    #[error("postcard encode failed: {0}")]
    Encode(#[from] postcard::Error),
    #[error("postcard decode failed: {0}")]
    Decode(postcard::Error),
    #[error("idl pack failed: {0}")]
    Idl(#[from] milon_idl_core::Error),
    #[error(transparent)]
    Crypto(#[from] milon_crypto::error::Error),
    #[error("invalid response: {message}")]
    InvalidResponse { message: String },
    #[error("provider call already finished")]
    AlreadyFinished,
    #[error("filler fields are missing: {missing}")]
    MissingFillerFields { missing: String },
    #[error("filler loop exceeded {passes} passes")]
    FillerLoop { passes: usize },
    #[error("invalid transaction request: {reason}")]
    InvalidTransactionRequest { reason: String },
    #[error("transaction is not fully filled")]
    IncompleteTransaction,
    #[error("filler {name} failed: {source}")]
    Filler {
        name: &'static str,
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
}
