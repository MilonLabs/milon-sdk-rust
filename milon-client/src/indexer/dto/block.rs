//! Block-related data transfer objects.

use serde::{Deserialize, Serialize};

/// A summary of the latest block and aggregate indexer statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockOverview {
    /// The height of the latest indexed block.
    pub lasted_block: u64,
    /// The total number of indexed transactions.
    pub total_transactions: u64,
    /// The total number of indexed accounts.
    pub total_accounts: u64,
    /// The total number of indexed tokens.
    pub total_tokens: u64,
}

/// A block entry in a paginated block list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockListItem {
    /// The block height.
    pub block_height: u64,
    /// The block timestamp, when available.
    pub block_time: Option<u64>,
    /// The block proposer, when available.
    pub proposer: Option<String>,
    /// The number of transactions in the block.
    pub tx_count: u64,
    /// The block rewards, when available.
    pub rewards: Option<u64>,
    /// The amount of gas used by the block.
    pub gas_used: u64,
    /// The amount of fees burnt by the block, when available.
    pub burnt_fees: Option<u64>,
}

/// A page of blocks and its pagination state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockListPage {
    /// The blocks in this page.
    pub items: Vec<BlockListItem>,
    /// The requested page size.
    pub page_size: u16,
    /// Whether another page is available.
    pub has_more: bool,
    /// The cursor for the next page, when available.
    pub next_cursor: Option<String>,
}

/// A transaction outcome summary for a block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockTransactionSummary {
    /// The total number of transactions.
    pub total: u64,
    /// The number of successful transactions.
    pub succeeded: u64,
    /// The number of failed transactions.
    pub failed: u64,
}

/// Detailed information about a block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDetail {
    /// The block height.
    pub block_height: u64,
    /// The block timestamp, when available.
    pub block_time: Option<u64>,
    /// The block hash, when available.
    pub block_hash: Option<String>,
    /// The consensus epoch containing the block.
    pub epoch: u64,
    /// The consensus slot containing the block.
    pub slot: u64,
    /// The block rewards, when available.
    pub rewards: Option<u64>,
    /// The block leader, when available.
    pub leader: Option<String>,
    /// The transaction outcome summary.
    pub transactions: BlockTransactionSummary,
    /// The number of transfers in the block.
    pub transfer_count: u64,
    /// The amount of gas used by the block.
    pub gas_used: u64,
}
