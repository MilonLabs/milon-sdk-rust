//! SDK chain identifier value type.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ChainId(u64);

impl ChainId {
    /// Creates a chain identifier from its numeric value.
    #[inline]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    #[inline]
    /// Returns the numeric chain identifier.
    pub const fn get(self) -> u64 {
        self.0
    }

    #[inline]
    /// Returns the big-endian wire representation.
    pub const fn to_be_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

impl From<u64> for ChainId {
    #[inline]
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

impl From<ChainId> for u64 {
    #[inline]
    fn from(chain_id: ChainId) -> Self {
        chain_id.get()
    }
}

impl Display for ChainId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::ChainId;

    #[test]
    fn converts_to_and_from_u64() {
        let chain_id = ChainId::new(900_000_001);

        assert_eq!(chain_id.get(), 900_000_001);
        assert_eq!(ChainId::from(900_000_001), chain_id);
        assert_eq!(u64::from(chain_id), 900_000_001);
        assert_eq!(chain_id.to_be_bytes(), 900_000_001_u64.to_be_bytes());
    }

    #[test]
    fn postcard_matches_u64_wire() {
        let raw = 900_000_001_u64;
        let chain_id = ChainId::new(raw);

        assert_eq!(
            postcard::to_allocvec(&chain_id).unwrap(),
            postcard::to_allocvec(&raw).unwrap()
        );
    }
}
