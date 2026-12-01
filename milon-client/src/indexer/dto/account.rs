//! Account-related data transfer objects.

use serde::{Deserialize, Serialize};

/// An account signer row returned by a public-key lookup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountByPublicKeyItem {
    /// Account address encoded with the SDK default bs58 format.
    pub account: String,
    /// Signer position in the account control set.
    pub signer_index: u16,
    /// Signer weight in the account control set.
    pub weight: u64,
    /// Required account authorization threshold.
    pub threshold: u64,
    /// Block height at which this signer snapshot was updated.
    #[serde(default, skip_serializing)]
    pub updated_block: u64,
}

/// An account's selected-token balance in a top-account listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopAccountItem {
    /// Account address encoded with the SDK default bs58 format.
    pub account: String,
    /// Current selected-token balance in raw units.
    pub balance: Option<u64>,
    /// Percentage of the selected-token supply represented by this account.
    pub percentage: Option<f64>,
    /// Number of indexed transactions related to this account.
    pub transaction_count: u64,
    /// Timestamp in milliseconds of the latest related transaction.
    pub last_transaction_time: Option<u64>,
}

/// A page of accounts ordered by the selected ranking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopAccountsPage {
    /// Selected token address, when one was requested.
    pub token: Option<String>,
    /// Accounts in this page.
    pub items: Vec<TopAccountItem>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Aggregate account counters for the indexer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopAccountsOverview {
    /// Total number of indexed accounts.
    pub total_accounts: u64,
    /// Number of positive-balance holders for the selected token.
    pub token_holders: u64,
}

/// One token balance row returned for an account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTokenListItem {
    /// Token metadata associated with this balance.
    pub metadata: super::token::TokenMetadata,
    /// Account balance in raw units.
    pub balance: u64,
}

/// A page of token balances for one account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTokenListPage {
    /// Token balance items in this page.
    pub items: Vec<AccountTokenListItem>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// A snapshot of a DID document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DidSnapshot {
    /// DID document bytes as indexed from chain state.
    pub document: Vec<u8>,
    /// Whether the DID was deactivated at the last update.
    pub deactivated: bool,
    /// DID document version.
    pub version: u64,
    /// Block height at which this snapshot was updated.
    #[serde(default, skip_serializing)]
    pub updated_block: u64,
}

/// Account information assembled from indexed account and DID state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    /// Account address encoded with the SDK default bs58 format.
    pub account: String,
    /// Current native chain-token balance in raw units.
    pub native_token_balance: u64,
    /// Total number of indexed transactions involving this account.
    pub total_transactions: u64,
    /// Canonical account DID, when one exists.
    pub did: Option<String>,
    /// Most recently indexed managed-name display value.
    pub display_name: Option<String>,
    /// Timestamp of the successful DID creation, in milliseconds.
    pub created_on: Option<u64>,
    /// Timestamp of the latest indexed transaction, in milliseconds.
    pub latest_activity: Option<u64>,
    /// Current DID deactivation state.
    pub deactivated: Option<bool>,
    /// Block height of the last DID state transition.
    #[serde(default, skip_serializing)]
    pub updated_block: Option<u64>,
}
