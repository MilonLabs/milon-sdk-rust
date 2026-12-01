//! JSON-RPC request identifiers.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Id {
    Number(u64),
    String(String),
    Null,
}

impl From<u64> for Id {
    #[inline]
    fn from(value: u64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for Id {
    #[inline]
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for Id {
    #[inline]
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}
