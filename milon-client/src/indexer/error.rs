pub use client_common::{EnvelopeError as IndexerError, TransportError};

/// Result returned by typed indexer operations.
pub type IndexerResult<T> = Result<T, IndexerError>;
