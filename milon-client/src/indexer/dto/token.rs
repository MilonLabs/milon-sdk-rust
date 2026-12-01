//! Token-related data transfer objects.

use serde::{Deserialize, Serialize};

/// One account/token balance cell returned by a balance query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceCell {
    /// Holder account address encoded with the SDK default bs58 format.
    pub address: String,
    /// Token address encoded with the SDK default bs58 format.
    pub token: String,
    /// Current token balance in raw units.
    pub balance: u64,
}

/// Token information assembled from metadata, supply, and statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenInfo {
    /// Token address encoded with the SDK default bs58 format.
    pub token: String,
    /// Optional token metadata snapshot.
    pub metadata: Option<TokenInfoItem>,
    /// Optional token supply snapshot.
    pub supply: Option<TokenSupply>,
    /// Optional token statistics snapshot.
    pub stats: Option<TokenStats>,
}

/// Token metadata together with its creator account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenInfoItem {
    /// Creator account address encoded with the SDK default bs58 format.
    pub creator: String,
    /// Token metadata snapshot.
    pub metadata: TokenMetadata,
}

/// One token in the token list endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenListItem {
    /// Token metadata snapshot.
    pub metadata: TokenMetadata,
    /// Total supply in raw units.
    pub amount: u64,
    /// Number of accounts with a positive indexed balance.
    pub holders: u64,
    /// Total indexed transactions related to this token.
    pub transactions: u64,
}

/// A page of token list items.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenListPage {
    /// Token items in this page.
    pub items: Vec<TokenListItem>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// Last committed indexer block represented by this response.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_block: Option<u64>,
}

/// A page containing only token metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenMetadataPage {
    /// Token metadata items in this page.
    pub items: Vec<TokenMetadata>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Aggregate counters for all indexed tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokensOverview {
    /// Total number of indexed tokens.
    pub total_tokens: u64,
    /// Number of verified tokens.
    pub verified_tokens: Option<u64>,
    /// Total indexed token transfer and transfer-from instruction count.
    pub total_transfers: u64,
}

/// Detail and aggregate counters for one indexed token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenOverview {
    /// Optional token metadata snapshot.
    pub metadata: Option<TokenMetadata>,
    /// Total supply in raw units.
    pub total_supply: Option<u64>,
    /// Creator account address encoded with the SDK default bs58 format.
    pub creator: String,
    /// Creator DID.
    pub did: Option<String>,
    /// Creator DID display name.
    pub did_name: Option<String>,
    /// Current number of positive-balance holders.
    pub holders: u64,
    /// Total indexed token transfer and transfer-from instruction count.
    pub total_transfers: u64,
}

/// An address enriched with optional indexed DID information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressDidInfo {
    /// Address encoded with the SDK default bs58 format.
    pub address: String,
    /// Optional managed-name alias.
    pub alias: Option<String>,
    /// Optional avatar URI.
    pub avatar_uri: Option<String>,
    /// Optional structured DID name.
    pub did_name: Option<DidName>,
    /// Optional canonical DID.
    pub did: Option<String>,
}

/// Structured DID name.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DidName {
    pub alias: String,
    pub suffix: u32,
}

/// One successful Token `Transfer` event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenTransferItem {
    /// Transaction hash encoded with the SDK default bs58 format.
    pub tx_hash: String,
    /// Block height containing the event.
    pub block_height: u64,
    /// Transaction timestamp in milliseconds.
    pub tx_time: Option<u64>,
    /// Sender address and optional DID information.
    pub sender: AddressDidInfo,
    /// Recipient address and optional DID information.
    pub to: AddressDidInfo,
    /// Transfer amount in raw units.
    pub amount: u64,
    /// Transaction gas fee in raw units.
    pub gas_fee: u64,
}

/// A page of token transfer transactions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenTransferPage {
    /// Token metadata snapshot shared by every transfer item in this page.
    pub token: TokenMetadata,
    /// Transfer transactions in this page.
    pub items: Vec<TokenTransferItem>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// One positive-balance Token holder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenHolderListItem {
    /// Holder account and optional DID information.
    pub account: AddressDidInfo,
    /// Holder balance in raw units.
    pub amount: u64,
    /// Holder share of total supply.
    pub percentage: String,
}

/// A page of Token holders ordered by balance descending.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenHolderPage {
    /// Token metadata snapshot shared by every holder item in this page.
    pub token: TokenMetadata,
    pub items: Vec<TokenHolderListItem>,
    pub page_size: u16,
    pub has_more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// One token metadata snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenMetadata {
    /// Token address encoded with the SDK default bs58 format.
    pub token: String,
    /// Human-readable token name.
    pub name: Option<String>,
    /// Human-readable token symbol.
    pub symbol: Option<String>,
    /// Token decimal precision.
    pub decimals: Option<u8>,
    /// Token icon URL.
    pub icon_url: Option<String>,
    /// Token verification state.
    pub verified: Option<bool>,
    /// Block height at which this metadata snapshot was updated.
    #[serde(default, skip_serializing)]
    pub updated_block: u64,
}

/// One token supply snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSupply {
    /// Total minted supply in raw units.
    pub total_supply: u64,
    /// Block height at which this snapshot was updated.
    #[serde(default, skip_serializing)]
    pub updated_block: u64,
}

/// Aggregate indexed statistics for one token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenStats {
    /// Number of holders at the last indexed update.
    pub holder_count: u64,
    /// Total number of token-related transactions.
    pub total_tx_count: u64,
    /// Total number of indexed transfer and transfer-from transactions.
    pub total_transfer_count: u64,
    /// Block height at which this snapshot was updated.
    #[serde(default, skip_serializing)]
    pub updated_block: u64,
}
