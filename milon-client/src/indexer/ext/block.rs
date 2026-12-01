//! Typed block endpoint methods.

use crate::indexer::{
    BlockDetail, BlockListPage, BlockOverview, CursorPage, IndexerRequest, IndexerResult, Provider,
};
use http::Method;
use std::future::Future;

/// Provides typed access to block indexer endpoints.
pub trait IndexerBlockExt: Provider {
    /// Fetches the aggregate block and indexer overview.
    fn blocks_overview(&self) -> impl Future<Output = IndexerResult<BlockOverview>> + Send + '_ {
        async {
            let req = IndexerRequest::new(Method::GET, "blocks/overview");
            Ok(self.root().client().execute(req).await?)
        }
    }

    /// Fetches one cursor-paginated page of indexed blocks.
    fn blocks(
        &self,
        page: CursorPage,
    ) -> impl Future<Output = IndexerResult<BlockListPage>> + Send + '_ {
        async move {
            crate::indexer::query::validate_page_size(page.page_size)?;
            let mut request = IndexerRequest::new(Method::GET, "blocks");
            if let Some(cursor) = page.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", page.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches detailed information for one block height, when indexed.
    fn block(
        &self,
        height: u64,
    ) -> impl Future<Output = IndexerResult<Option<BlockDetail>>> + Send + '_ {
        async move {
            let req = IndexerRequest::new(Method::GET, format!("blocks/{height}"));
            Ok(self.root().client().execute_optional(req).await?)
        }
    }
}

impl<T> IndexerBlockExt for T where T: Provider {}
