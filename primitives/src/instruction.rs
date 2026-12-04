//! Chain-wide packed instruction newtype.

use crate::{ChainId, TxHash, transaction::IX_HASH_DOMAIN};
use bytes::Bytes;
use milon_crypto::hash32_hasher;
use serde::{Deserialize, Serialize};

/// Each packed instruction contains at least an `app_id` and a little-endian `u16` discriminator.
pub const MIN_PACKED_INSTRUCTION_LEN: usize = 3;

/// Maximum wire size in bytes of a single packed instruction.
pub const MAX_PACKED_INSTRUCTION_LEN: usize = 64 * 1024;

/// Raw wire bytes of a single on-chain application instruction.
///
/// This type owns its bytes. Decoders validate the length against
/// [`MIN_PACKED_INSTRUCTION_LEN`] and [`MAX_PACKED_INSTRUCTION_LEN`].
#[repr(transparent)]
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PackedInstruction(Vec<u8>);

impl PackedInstruction {
    /// Creates a packed instruction from raw bytes.
    #[inline]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns a read-only slice.
    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// Returns the underlying `Vec<u8>`.
    #[inline]
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }

    /// Returns the underlying byte buffer.
    #[inline]
    pub fn into_bytes(self) -> Bytes {
        Bytes::from(self.0)
    }

    /// IxHash = Blake3(MILON_ROOT || IX_HASH_DOMAIN || chain_id || wire).
    pub fn ix_hash(&self, chain_id: ChainId) -> TxHash {
        Self::hash_wire(self.as_slice(), chain_id)
    }

    /// Computes the instruction hash directly from borrowed packed wire bytes.
    pub fn hash_wire(wire: &[u8], chain_id: ChainId) -> TxHash {
        let mut hasher = hash32_hasher(IX_HASH_DOMAIN);
        hasher.update(&chain_id.to_be_bytes());
        hasher.update(wire);
        TxHash::from(*hasher.finalize().as_bytes())
    }
}

impl AsRef<[u8]> for PackedInstruction {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl From<Vec<u8>> for PackedInstruction {
    #[inline]
    fn from(bytes: Vec<u8>) -> Self {
        Self::new(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn into_vec_and_into_bytes_preserve_content() {
        let raw = vec![1u8, 2, 3, 4, 5];

        let packed = PackedInstruction::new(raw.clone());
        assert_eq!(packed.as_slice(), raw.as_slice());
        assert_eq!(packed.into_vec(), raw);

        let raw = vec![9u8, 8, 7];
        let packed = PackedInstruction::from(raw.clone());
        assert_eq!(packed.as_ref(), &[9, 8, 7]);
        let bytes: bytes::Bytes = packed.into_bytes();
        assert_eq!(bytes.as_ref(), raw.as_slice());
    }

    #[test]
    fn postcard_wire_matches_vec_u8() {
        let raw = vec![255u8, 0, 1, 2];
        let packed = PackedInstruction::new(raw.clone());

        assert_eq!(
            postcard::to_allocvec(&packed).unwrap(),
            postcard::to_allocvec(&raw).unwrap()
        );

        let decoded: PackedInstruction =
            postcard::from_bytes(&postcard::to_allocvec(&raw).unwrap()).unwrap();
        assert_eq!(decoded.as_slice(), raw.as_slice());
    }

    #[test]
    fn packed_instruction_length_constants_match_chain_limits() {
        assert_eq!(MIN_PACKED_INSTRUCTION_LEN, 3);
        assert_eq!(MAX_PACKED_INSTRUCTION_LEN, 64 * 1024);
    }
}
