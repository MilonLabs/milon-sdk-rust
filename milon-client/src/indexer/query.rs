//! Public typed query and pagination parameters.

pub use crate::indexer::pagination::CursorPage;
use crate::indexer::{IndexerError, IndexerResult};
use milon_primitives::B160;

const DEFAULT_PAGE_SIZE: u16 = 20;

pub(crate) fn validate_page_size(page_size: u16) -> IndexerResult<()> {
    if (1..=5_000).contains(&page_size) {
        Ok(())
    } else {
        Err(IndexerError::InvalidRequest {
            reason: "page_size must be between 1 and 5000".to_owned(),
        })
    }
}

/// Query parameters for token balances belonging to one account.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountTokenQuery {
    /// Account whose token balances are requested.
    pub account: B160,
    /// Optional token address filter.
    pub keywords: Option<B160>,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl AccountTokenQuery {
    /// Creates an account-token query with default optional filters and page size.
    #[must_use]
    pub fn new(account: B160) -> Self {
        Self {
            account,
            keywords: None,
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }

    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for the tokens currently owned by one account.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnedTokenListQuery {
    /// Account whose current token ownership is requested.
    pub account: B160,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl OwnedTokenListQuery {
    /// Creates an owned-token query with default pagination.
    #[must_use]
    pub fn new(account: B160) -> Self {
        Self {
            account,
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }

    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for the top-account ranking endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TopAccountsQuery {
    /// Optional token address used for ranking.
    pub token: Option<B160>,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl Default for TopAccountsQuery {
    fn default() -> Self {
        Self {
            token: None,
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }
}

impl TopAccountsQuery {
    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for the indexed token list endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenListQuery {
    /// Optional token address or keyword filter.
    pub keywords: Option<B160>,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Return tokens indexed since this block, when specified.
    pub since_block: Option<u64>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl Default for TokenListQuery {
    fn default() -> Self {
        Self {
            keywords: None,
            cursor: None,
            since_block: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }
}

impl TokenListQuery {
    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for transfers of one token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenTransfersQuery {
    /// Token whose transfers are requested.
    pub token: B160,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl TokenTransfersQuery {
    /// Creates a token-transfer query with default pagination.
    #[must_use]
    pub fn new(token: B160) -> Self {
        Self {
            token,
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }

    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for holders of one token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenHoldersQuery {
    /// Token whose holders are requested.
    pub token: B160,
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
}

impl TokenHoldersQuery {
    /// Creates a token-holder query with default pagination.
    #[must_use]
    pub fn new(token: B160) -> Self {
        Self {
            token,
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }

    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}

/// Query parameters for the indexed transaction list endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransactionQuery {
    /// Opaque continuation cursor.
    pub cursor: Option<String>,
    /// Maximum number of records to return.
    pub page_size: u16,
    /// Optional block-height filter.
    pub block_height: Option<u64>,
    /// Optional account filter.
    pub account: Option<B160>,
}

impl Default for TransactionQuery {
    fn default() -> Self {
        Self {
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
            block_height: None,
            account: None,
        }
    }
}

impl TransactionQuery {
    /// Validates this query against the indexer request contract.
    pub fn validate(&self) -> IndexerResult<()> {
        validate_page_size(self.page_size)
    }
}
