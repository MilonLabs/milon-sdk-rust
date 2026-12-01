//! Typed token endpoint methods.

use crate::indexer::{
    CursorPage, IndexerError, IndexerRequest, IndexerResult, Provider, TokenHolderPage,
    TokenHoldersQuery, TokenInfo, TokenListPage, TokenListQuery, TokenMetadata, TokenMetadataPage,
    TokenOverview, TokenTransferPage, TokenTransfersQuery, TokensOverview, ext::encode_json,
};
use http::Method;
use milon_primitives::B160;
use serde::Serialize;
use std::future::Future;

const MAX_BALANCE_DIMENSION: usize = 100;
const MAX_BALANCE_PAIRS: usize = 10_000;
const MAX_METADATA_QUERY: usize = 1_000;

#[derive(Serialize)]
struct TokenBalancesRequest {
    addresses: Vec<String>,
    tokens: Vec<String>,
}

#[derive(Serialize)]
struct TokenMetadataQueryRequest {
    token_address: Vec<String>,
}

fn validate_balance_lengths(accounts: usize, tokens: usize) -> IndexerResult<()> {
    if !(1..=MAX_BALANCE_DIMENSION).contains(&accounts)
        || !(1..=MAX_BALANCE_DIMENSION).contains(&tokens)
    {
        return Err(IndexerError::InvalidRequest {
            reason: format!(
                "balance dimensions must each be between 1 and {MAX_BALANCE_DIMENSION}"
            ),
        });
    }
    if accounts
        .checked_mul(tokens)
        .is_none_or(|pairs| pairs > MAX_BALANCE_PAIRS)
    {
        return Err(IndexerError::InvalidRequest {
            reason: format!("balance cartesian product must not exceed {MAX_BALANCE_PAIRS}"),
        });
    }
    Ok(())
}

fn balances_request(
    path: &'static str,
    accounts: &[B160],
    tokens: &[B160],
) -> IndexerResult<IndexerRequest> {
    validate_balance_lengths(accounts.len(), tokens.len())?;
    let body = TokenBalancesRequest {
        addresses: accounts.iter().map(|account| account.to_bs58()).collect(),
        tokens: tokens.iter().map(|token| token.to_bs58()).collect(),
    };
    Ok(IndexerRequest::new(Method::POST, path).with_body(encode_json(&body)?))
}

/// Provides typed access to token indexer endpoints.
pub trait IndexerTokenExt: Provider {
    /// Fetches balances for every account/token pair in the supplied batches.
    fn token_balances<'a>(
        &'a self,
        accounts: &'a [B160],
        tokens: &'a [B160],
    ) -> impl Future<Output = IndexerResult<Vec<crate::indexer::BalanceCell>>> + Send + 'a {
        async move {
            let request = balances_request("tokens/balances", accounts, tokens)?;
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches realtime balances for every account/token pair in the supplied batches.
    fn realtime_token_balances<'a>(
        &'a self,
        accounts: &'a [B160],
        tokens: &'a [B160],
    ) -> impl Future<Output = IndexerResult<Vec<crate::indexer::BalanceCell>>> + Send + 'a {
        async move {
            let request = balances_request("tokens/balances/realtime", accounts, tokens)?;
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches metadata snapshots for the supplied token addresses.
    fn query_token_metadata<'a>(
        &'a self,
        tokens: &'a [B160],
    ) -> impl Future<Output = IndexerResult<Vec<TokenMetadata>>> + Send + 'a {
        async move {
            if tokens.len() > MAX_METADATA_QUERY {
                return Err(IndexerError::InvalidRequest {
                    reason: format!("token metadata query must not exceed {MAX_METADATA_QUERY}"),
                });
            }
            let body = TokenMetadataQueryRequest {
                token_address: tokens.iter().map(|token| token.to_bs58()).collect(),
            };
            let request =
                IndexerRequest::new(Method::POST, "tokens/query").with_body(encode_json(&body)?);
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches assembled metadata, supply, and statistics for one token.
    fn token_info(
        &self,
        token: B160,
    ) -> impl Future<Output = IndexerResult<TokenInfo>> + Send + '_ {
        async move {
            let request = IndexerRequest::new(Method::GET, format!("tokens/{}", token.to_bs58()));
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of indexed tokens.
    fn tokens(
        &self,
        query: TokenListQuery,
    ) -> impl Future<Output = IndexerResult<TokenListPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "tokens");
            if let Some(keywords) = query.keywords {
                request = request.with_query_pair("keywords", keywords.to_bs58());
            }
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            if let Some(since_block) = query.since_block {
                request = request.with_query_pair("since_block", since_block.to_string());
            }
            request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of token metadata snapshots.
    fn token_metadata(
        &self,
        page: CursorPage,
    ) -> impl Future<Output = IndexerResult<TokenMetadataPage>> + Send + '_ {
        async move {
            crate::indexer::query::validate_page_size(page.page_size)?;
            let mut request = IndexerRequest::new(Method::GET, "tokens/metadata");
            if let Some(cursor) = page.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", page.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches aggregate counters for all indexed tokens.
    fn tokens_overview(&self) -> impl Future<Output = IndexerResult<TokensOverview>> + Send + '_ {
        async {
            let req = IndexerRequest::new(Method::GET, "tokens/overview");
            Ok(self.root().client().execute(req).await?)
        }
    }

    /// Fetches detail and aggregate counters for one indexed token.
    fn token_overview(
        &self,
        token: B160,
    ) -> impl Future<Output = IndexerResult<TokenOverview>> + Send + '_ {
        async move {
            let request = IndexerRequest::new(Method::GET, "token/overview")
                .with_query_pair("token", token.to_bs58());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of transfers for one token.
    fn token_transfers(
        &self,
        query: TokenTransfersQuery,
    ) -> impl Future<Output = IndexerResult<TokenTransferPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "token/transfers")
                .with_query_pair("token", query.token.to_bs58());
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of indexed holders for one token.
    fn token_holders(
        &self,
        query: TokenHoldersQuery,
    ) -> impl Future<Output = IndexerResult<TokenHolderPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "token/holders")
                .with_query_pair("token", query.token.to_bs58());
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }
}

impl<T> IndexerTokenExt for T where T: Provider {}
