//! Convenience methods for the typed indexer API domains.

mod account;
mod block;
mod token;
mod transaction;

use crate::indexer::{IndexerError, IndexerResult};
pub use account::IndexerAccountExt;
pub use block::IndexerBlockExt;
use bytes::Bytes;
use serde::Serialize;
pub use token::IndexerTokenExt;
pub use transaction::IndexerTransactionExt;

pub(crate) fn encode_json<T>(payload: &T) -> IndexerResult<Bytes>
where
    T: Serialize,
{
    serde_json::to_vec(payload)
        .map(Bytes::from)
        .map_err(|error| IndexerError::InvalidRequest {
            reason: format!("failed to encode indexer request: {error}"),
        })
}
