const DEFAULT_PAGE_SIZE: u16 = 20;
const MIN_PAGE_SIZE: u16 = 1;
const MAX_PAGE_SIZE: u16 = 5_000;

/// Opaque cursor pagination shared by HTTP API clients.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CursorPage {
    /// The opaque continuation cursor supplied by the server.
    pub cursor: Option<String>,
    /// The requested or returned page size.
    pub page_size: u16,
}

impl CursorPage {
    /// Returns the page size.
    #[must_use]
    pub const fn page_size(&self) -> u16 {
        self.page_size
    }

    /// Validates the common pagination contract.
    pub fn validate(&self) -> Result<(), String> {
        if (MIN_PAGE_SIZE..=MAX_PAGE_SIZE).contains(&self.page_size) {
            Ok(())
        } else {
            Err(format!(
                "page_size must be between {MIN_PAGE_SIZE} and {MAX_PAGE_SIZE}"
            ))
        }
    }
}

impl Default for CursorPage {
    fn default() -> Self {
        Self {
            cursor: None,
            page_size: DEFAULT_PAGE_SIZE,
        }
    }
}
