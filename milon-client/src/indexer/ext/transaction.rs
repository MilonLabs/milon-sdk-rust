//! Typed transaction endpoint methods.

use crate::indexer::{
    IndexerRequest, IndexerResult, Provider, TransInfo, TransactionListPage, TransactionOverview,
    TransactionQuery,
};
use http::Method;
use milon_primitives::B256;
use std::future::Future;

/// Provides typed access to transaction indexer endpoints.
pub trait IndexerTransactionExt: Provider {
    /// Fetches aggregate transaction counters for the indexer.
    fn transactions_overview(
        &self,
    ) -> impl Future<Output = IndexerResult<TransactionOverview>> + Send + '_ {
        async {
            let req = IndexerRequest::new(Method::GET, "transactions/overview");
            Ok(self.root().client().execute(req).await?)
        }
    }

    /// Fetches full transaction details from the remote chain endpoint.
    fn transaction(
        &self,
        hash: B256,
    ) -> impl Future<Output = IndexerResult<TransInfo>> + Send + '_ {
        async move {
            let request =
                IndexerRequest::new(Method::GET, format!("remote/txn/{}", hash.to_bs58()));
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of indexed transactions.
    fn transactions(
        &self,
        query: TransactionQuery,
    ) -> impl Future<Output = IndexerResult<TransactionListPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "transactions");
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            request = request.with_query_pair("page_size", query.page_size.to_string());
            if let Some(block_height) = query.block_height {
                request = request.with_query_pair("block_height", block_height.to_string());
            }
            if let Some(account) = query.account {
                request = request.with_query_pair("account", account.to_bs58());
            }
            Ok(self.root().client().execute(request).await?)
        }
    }
}

impl<T> IndexerTransactionExt for T where T: Provider {}
