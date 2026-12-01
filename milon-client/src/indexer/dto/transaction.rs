//! Transaction-related data transfer objects.

use milon_idl_core::Token;
use serde::{Deserialize, Serialize};

/// A decoded transaction returned by the transaction-detail endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransInfo {
    /// Transaction hash encoded with the SDK default bs58 format.
    pub tx_hash: String,
    /// Indexed transaction execution status.
    pub status: TransactionStatus,
    /// Application error code reported by a failed transaction.
    pub error_code: Option<u16>,
    /// Application error name reported by a failed transaction.
    pub error_reason: Option<String>,
    /// Block height containing the transaction.
    pub block_height: u64,
    /// Block timestamp in milliseconds.
    pub time: Option<u64>,
    /// Transaction payer address encoded with the SDK default bs58 format.
    pub payer: Option<String>,
    /// Amount derived from the first recognized instruction.
    pub amount: Option<TransactionAmount>,
    /// Transaction fee in raw units.
    pub fee: u64,
    /// Decoded IDL token carried by the transaction instruction.
    pub instructions: Token,
}

/// Indexed transaction execution status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransactionStatus {
    /// The transaction is pending.
    Pending,
    /// The transaction executed successfully.
    Succeeded,
    /// The transaction execution failed.
    Failed,
}

/// Numeric application metadata attached to an instruction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionApp {
    /// Numeric application identifier.
    pub app_id: u8,
    /// Registered application name.
    pub app_name: Option<String>,
}

/// An amount and its token identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionAmount {
    /// Integer base-unit amount.
    pub raw: u64,
    /// Raw amount repeated for compatibility.
    pub ui: Option<u64>,
    /// Token identity and optional metadata.
    pub token: TransactionToken,
}

/// Token identity used in a transaction amount.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionToken {
    /// Token address encoded with the SDK default bs58 format.
    pub address: String,
    /// Indexed token symbol.
    pub symbol: Option<String>,
    /// Indexed token decimal precision.
    pub decimals: Option<u8>,
}

/// Optional decoded amount and gas information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmountInfo {
    /// Business amount in raw units.
    pub value: Option<u64>,
    /// Gas amount in raw units.
    pub gas: Option<u64>,
}

/// One decoded outer instruction in a transaction list item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionInstruction {
    /// Numeric application identifier.
    pub app_id: u16,
    /// Human-readable application name.
    pub app_name: String,
    /// Decoded instruction name.
    pub instruction_name: String,
}

/// One transaction in a transaction list page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionListItem {
    /// Transaction hash encoded with the SDK default bs58 format.
    pub tx_hash: String,
    /// Indexed transaction execution status.
    pub status: TransactionStatus,
    /// Application error code reported by a failed transaction.
    pub error_code: Option<u16>,
    /// Application error name reported by a failed transaction.
    pub error_reason: Option<String>,
    /// Block height containing the transaction.
    pub block_height: u64,
    /// Block timestamp in milliseconds.
    pub time: Option<u64>,
    /// Transaction signer or payer address.
    pub payer: Option<String>,
    /// Decoded outer instructions in transaction order.
    pub instructions: Vec<TransactionInstruction>,
    /// Transaction fee in raw units.
    pub fee: u64,
}

/// A page of transaction list items.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionListPage {
    /// Transactions in this page.
    pub items: Vec<TransactionListItem>,
    /// Maximum item count requested for this response.
    pub page_size: u16,
    /// Whether another response page is available.
    pub has_more: bool,
    /// Opaque cursor for the next page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Aggregate transaction counters for the indexer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionOverview {
    /// Total number of indexed transactions.
    pub total: u64,
}
