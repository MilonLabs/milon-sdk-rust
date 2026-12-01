//! SDK-facing transparent 64-bit bitmap wire type.

use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bitmap64(u64);

impl Bitmap64 {
    /// Number of bits represented by this bitmap.
    pub const BITS: u8 = 64;

    #[inline]
    /// Creates a bitmap from its raw u64 representation.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    #[inline]
    /// Returns the raw u64 representation.
    pub const fn raw(self) -> u64 {
        self.0
    }

    #[inline]
    /// Returns true when no bits are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    /// Tests a bit position. Positions greater than 63 are invalid.
    pub fn test(self, bit: u8) -> bool {
        debug_assert!(bit < Self::BITS);
        (self.0 >> bit) & 1 != 0
    }

    #[inline]
    /// Returns a bitmap with the selected bit set.
    pub fn set(self, bit: u8) -> Self {
        debug_assert!(bit < Self::BITS);
        Self(self.0 | (1 << bit))
    }
}

#[cfg(test)]
mod tests {
    use super::Bitmap64;

    #[test]
    fn postcard_encoding_matches_raw_u64() {
        let bitmap = postcard::to_allocvec(&Bitmap64::from_raw(42)).unwrap();
        let raw = postcard::to_allocvec(&42_u64).unwrap();

        assert_eq!(bitmap, raw);
        assert_eq!(postcard::from_bytes::<Bitmap64>(&raw).unwrap().raw(), 42);
    }

    #[test]
    fn set_marks_selected_bit() {
        let bitmap = Bitmap64::from_raw(0).set(3);

        assert_eq!(bitmap.raw(), 0b1000);
        assert!(bitmap.test(3));
        assert!(!bitmap.test(2));
    }
}
