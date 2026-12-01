//! Typed account endpoint methods.

use crate::indexer::{
    AccountByPublicKeyItem, AccountInfo, AccountTokenListPage, AccountTokenQuery, DidSnapshot,
    IndexerError, IndexerRequest, IndexerResult, OwnedTokenListQuery, Provider, TokenListPage,
    TopAccountsOverview, TopAccountsPage, TopAccountsQuery, ext::encode_json,
};
use http::Method;
use milon_crypto::PublicKey;
use milon_primitives::B160;
use serde::Serialize;
use std::future::Future;

const MAX_BATCH_ITEMS: usize = 100;

#[derive(Serialize)]
struct PublicKeysRequest<'a> {
    public_key: Vec<&'a [u8]>,
}

#[derive(Serialize)]
struct DidBatchRequest<'a> {
    addresses: Vec<&'a [u8]>,
}

fn validate_batch_len(length: usize) -> IndexerResult<()> {
    if length <= MAX_BATCH_ITEMS {
        Ok(())
    } else {
        Err(IndexerError::InvalidRequest {
            reason: format!("batch size must not exceed {MAX_BATCH_ITEMS}"),
        })
    }
}

/// Provides typed access to account indexer endpoints.
pub trait IndexerAccountExt: Provider {
    /// Resolves account signer rows for each supplied public key in input order.
    fn accounts_by_public_keys<'a>(
        &'a self,
        public_keys: &'a [PublicKey],
    ) -> impl Future<Output = IndexerResult<Vec<Vec<AccountByPublicKeyItem>>>> + Send + 'a {
        async move {
            validate_batch_len(public_keys.len())?;
            let body = PublicKeysRequest {
                public_key: public_keys.iter().map(PublicKey::as_bytes).collect(),
            };
            let request = IndexerRequest::new(Method::POST, "accounts/by-public-key")
                .with_body(encode_json(&body)?);
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one account's cursor-paginated token balance list.
    fn account_token_list(
        &self,
        query: AccountTokenQuery,
    ) -> impl Future<Output = IndexerResult<AccountTokenListPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "account/token-list")
                .with_query_pair("account", query.account.to_bs58());
            if let Some(keywords) = query.keywords {
                request = request.with_query_pair("keywords", keywords.to_bs58());
            }
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one account's cursor-paginated list of currently owned tokens.
    fn owned_token_list(
        &self,
        query: OwnedTokenListQuery,
    ) -> impl Future<Output = IndexerResult<TokenListPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "account/owned-token-list")
                .with_query_pair("account", query.account.to_bs58());
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Resolves DID snapshots for each supplied address in input order.
    fn batch_dids<'a>(
        &'a self,
        addresses: &'a [B160],
    ) -> impl Future<Output = IndexerResult<Vec<Option<DidSnapshot>>>> + Send + 'a {
        async move {
            validate_batch_len(addresses.len())?;
            let body = DidBatchRequest {
                addresses: addresses.iter().map(|address| address.as_slice()).collect(),
            };
            let request =
                IndexerRequest::new(Method::POST, "dids/batch").with_body(encode_json(&body)?);
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches indexed account and DID information for one account address.
    fn account_info(
        &self,
        account: B160,
    ) -> impl Future<Output = IndexerResult<AccountInfo>> + Send + '_ {
        async move {
            let request = IndexerRequest::new(Method::GET, "account/did")
                .with_query_pair("account", account.to_bs58());
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches aggregate account counters, optionally scoped to one token.
    fn accounts_overview(
        &self,
        token: Option<B160>,
    ) -> impl Future<Output = IndexerResult<TopAccountsOverview>> + Send + '_ {
        async move {
            let mut request = IndexerRequest::new(Method::GET, "accounts/overview");
            if let Some(token) = token {
                request = request.with_query_pair("token", token.to_bs58());
            }
            Ok(self.root().client().execute(request).await?)
        }
    }

    /// Fetches one cursor-paginated page of top-ranked accounts.
    fn top_accounts(
        &self,
        query: TopAccountsQuery,
    ) -> impl Future<Output = IndexerResult<TopAccountsPage>> + Send + '_ {
        async move {
            query.validate()?;
            let mut request = IndexerRequest::new(Method::GET, "accounts/top");
            if let Some(token) = query.token {
                request = request.with_query_pair("token", token.to_bs58());
            }
            if let Some(cursor) = query.cursor {
                request = request.with_query_pair("cursor", cursor);
            }
            let request = request.with_query_pair("page_size", query.page_size.to_string());
            Ok(self.root().client().execute(request).await?)
        }
    }
}

impl<T> IndexerAccountExt for T where T: Provider {}
