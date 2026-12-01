//! View wire types.

use serde::{Deserialize, Serialize};

/// Per-instruction failure payload returned by `view`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub struct TxErrorResp {
    pub code: u16,
    pub message: String,
    pub data: Vec<u8>,
}
