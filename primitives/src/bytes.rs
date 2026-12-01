//! Defines SDK byte containers used by generated IDL types.

use milon_crypto::Address;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    fmt,
    ops::{Deref, DerefMut},
    str::FromStr,
};

/// Owned variable-length bytes.
pub type Bytes = Vec<u8>;

/// Fixed-length bytes with stable tuple serialization.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FixedBytes<const N: usize>([u8; N]);

impl<const N: usize> FixedBytes<N> {
    /// The all-zero value for this byte length.
    pub const ZERO: Self = Self([0; N]);

    /// Creates a fixed-size byte value without copying.
    #[inline]
    pub const fn new(bytes: [u8; N]) -> Self {
        Self(bytes)
    }

    #[inline]
    /// Borrows the underlying fixed-size array.
    pub const fn as_array(&self) -> &[u8; N] {
        &self.0
    }

    #[inline]
    /// Borrows the bytes as a dynamically sized slice.
    pub const fn as_slice(&self) -> &[u8] {
        &self.0
    }

    #[inline]
    /// Consumes the value and returns its fixed-size array.
    pub const fn into_array(self) -> [u8; N] {
        self.0
    }

    #[inline]
    /// Borrows the value as a fixed-size byte array.
    pub const fn as_bytes(&self) -> &[u8; N] {
        self.as_array()
    }

    #[inline]
    /// Consumes the value and returns its fixed-size byte array.
    pub const fn to_bytes(self) -> [u8; N] {
        self.into_array()
    }

    #[inline]
    /// Encodes the bytes as a base58 string.
    pub fn to_bs58(self) -> String {
        bs58::encode(self.into_array()).into_string()
    }

    #[inline]
    /// Decodes a base58 string into exactly N bytes.
    pub fn from_bs58(value: &str) -> Result<Self, bs58::decode::Error> {
        bs58::decode(value.as_bytes())
            .into_array_const::<N>()
            .map(Self)
    }
}

impl<const N: usize> Default for FixedBytes<N> {
    #[inline]
    fn default() -> Self {
        Self::ZERO
    }
}

impl<const N: usize> AsRef<[u8]> for FixedBytes<N> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl<const N: usize> AsRef<[u8; N]> for FixedBytes<N> {
    #[inline]
    fn as_ref(&self) -> &[u8; N] {
        self.as_array()
    }
}

impl<const N: usize> AsMut<[u8]> for FixedBytes<N> {
    #[inline]
    fn as_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

impl<const N: usize> Deref for FixedBytes<N> {
    type Target = [u8; N];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_array()
    }
}

impl<const N: usize> DerefMut for FixedBytes<N> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<const N: usize> From<[u8; N]> for FixedBytes<N> {
    #[inline]
    fn from(bytes: [u8; N]) -> Self {
        Self::new(bytes)
    }
}

impl<const N: usize> From<FixedBytes<N>> for [u8; N] {
    #[inline]
    fn from(bytes: FixedBytes<N>) -> Self {
        bytes.into_array()
    }
}

impl<const N: usize> FromStr for FixedBytes<N> {
    type Err = bs58::decode::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_bs58(value)
    }
}

impl<const N: usize> fmt::Display for FixedBytes<N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_bs58())
    }
}

impl<const N: usize> IntoIterator for FixedBytes<N> {
    type IntoIter = std::array::IntoIter<u8, N>;
    type Item = u8;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<const N: usize> Serialize for FixedBytes<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        milon_crypto::serde_fixed_bytes::serialize(self.as_array(), serializer)
    }
}

impl<'de, const N: usize> Deserialize<'de> for FixedBytes<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        milon_crypto::serde_fixed_bytes::deserialize(deserializer, "fixed byte array").map(Self)
    }
}

/// 96-bit fixed bytes.
pub type B96 = FixedBytes<12>;

/// 144-bit fixed bytes.
pub type B144 = FixedBytes<18>;

/// 160-bit fixed bytes.
pub type B160 = FixedBytes<20>;

/// 256-bit fixed bytes.
pub type B256 = FixedBytes<32>;

impl From<Address> for B160 {
    fn from(value: Address) -> Self {
        Self { 0: value.digest }
    }
}

impl From<B160> for Address {
    fn from(value: B160) -> Self {
        Self { digest: value.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::{B96, B144, B160, B256, Bytes};

    #[test]
    fn byte_wrappers_preserve_postcard_layout() {
        let dynamic = vec![1_u8, 2, 3];
        let dynamic_bytes: Bytes = dynamic.clone();
        let fixed = [7_u8; 32];

        assert_eq!(
            postcard::to_allocvec(&dynamic_bytes).unwrap(),
            postcard::to_allocvec(&dynamic).unwrap()
        );
        assert_eq!(
            postcard::to_allocvec(&B256::from(fixed)).unwrap(),
            postcard::to_allocvec(&fixed).unwrap()
        );
        assert_eq!(
            postcard::to_allocvec(&B96::from([8_u8; 12])).unwrap(),
            postcard::to_allocvec(&[8_u8; 12]).unwrap()
        );
        assert_eq!(
            postcard::to_allocvec(&B144::from([9_u8; 18])).unwrap(),
            postcard::to_allocvec(&[9_u8; 18]).unwrap()
        );
        assert_eq!(
            postcard::to_allocvec(&B160::from([10_u8; 20])).unwrap(),
            postcard::to_allocvec(&[10_u8; 20]).unwrap()
        );
    }

    #[test]
    fn fixed_bytes_convert_without_allocation() {
        let fixed = [9_u8; 32];
        assert_eq!(B256::from(fixed).into_array(), fixed);
    }

    #[test]
    fn fixed_bytes_base58_round_trip() {
        let fixed = B256::from([11_u8; 32]);
        let encoded = fixed.to_bs58();

        assert_eq!(B256::from_bs58(&encoded), Ok(fixed));
        assert_eq!(encoded.parse::<B256>(), Ok(fixed));
        assert_eq!(fixed.to_string(), encoded);
    }
}
