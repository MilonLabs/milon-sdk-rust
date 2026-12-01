//! Typed access to the Milon indexer HTTP API.
//!
//! A complete HTTP provider can be assembled from an origin URL, an HTTP
//! transport, the default reliability middleware, and the provider builder.

pub mod dto;
mod error;
mod ext;
pub mod pagination;
mod query;

pub use client_common::{
    BoxTransport, DEFAULT_RETRY_TIMES, HttpClient, HttpTransport, Identity, IntoBoxTransport,
    Provider, ProviderBuilder, ProviderLayer, Request as IndexerRequest,
    Response as IndexerResponse, RetryPolicy as IndexerRetryPolicy, RootProvider, Stack,
    TraceLayer as IndexerTraceLayer, TraceService as IndexerTraceService, reliable_transport,
};
pub use dto::*;
pub use error::{IndexerError, IndexerResult, TransportError};
pub use ext::{IndexerAccountExt, IndexerBlockExt, IndexerTokenExt, IndexerTransactionExt};
pub type IndexerClient = HttpClient;
pub type IndexerClientBuilder<L> = client_common::HttpClientBuilder<L>;
pub use milon_crypto::PublicKey;
pub use milon_primitives::{B160, B256};
pub use query::{
    AccountTokenQuery, CursorPage, OwnedTokenListQuery, TokenHoldersQuery, TokenListQuery,
    TokenTransfersQuery, TopAccountsQuery, TransactionQuery,
};
pub const INDEXER_REQUEST_TIMEOUT: std::time::Duration = client_common::REQUEST_TIMEOUT;
