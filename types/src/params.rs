//! JSON-RPC parameter helpers.

use serde::{Serialize, Serializer, ser::SerializeSeq};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoParams;

#[derive(Clone, Debug, PartialEq, Eq)]
enum TxIdentifierBytes {
    Hash([u8; 32]),
    Id([u8; 12]),
    Raw(Vec<u8>),
}

/// Transaction hash or 12-byte transaction ID encoded as a Postcard byte string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TxIdentifierParam(TxIdentifierBytes);

impl TxIdentifierParam {
    #[inline]
    pub fn new(identifier: impl AsRef<[u8]>) -> Self {
        match identifier.as_ref() {
            bytes if bytes.len() == 12 => Self(TxIdentifierBytes::Id(
                bytes.try_into().expect("12-byte transaction ID"),
            )),
            bytes if bytes.len() == 32 => Self(TxIdentifierBytes::Hash(
                bytes.try_into().expect("32-byte transaction hash"),
            )),
            bytes => Self(TxIdentifierBytes::Raw(bytes.to_vec())),
        }
    }

    #[inline]
    pub const fn from_hash(tx_hash: [u8; 32]) -> Self {
        Self(TxIdentifierBytes::Hash(tx_hash))
    }

    #[inline]
    pub const fn from_id(tx_id: [u8; 12]) -> Self {
        Self(TxIdentifierBytes::Id(tx_id))
    }

    #[inline]
    fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            TxIdentifierBytes::Hash(bytes) => bytes,
            TxIdentifierBytes::Id(bytes) => bytes,
            TxIdentifierBytes::Raw(bytes) => bytes,
        }
    }
}

/// Backward-compatible name for transaction identifiers passed to RPC methods.
pub type TxHashParam = TxIdentifierParam;

impl Serialize for NoParams {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            serializer.serialize_seq(Some(0))?.end()
        } else {
            serializer.serialize_unit()
        }
    }
}

impl Serialize for TxIdentifierParam {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::{NoParams, TxHashParam};

    #[test]
    fn no_params_uses_an_empty_postcard_body_and_json_array() {
        assert!(postcard::to_allocvec(&NoParams).unwrap().is_empty());
        assert_eq!(serde_json::to_string(&NoParams).unwrap(), "[]");
    }

    #[test]
    fn transaction_hash_encodes_as_length_prefixed_bytes() {
        let encoded = postcard::to_allocvec(&TxHashParam::new([7_u8; 32])).unwrap();
        let decoded: Vec<u8> = postcard::from_bytes(&encoded).unwrap();

        assert_eq!(decoded, vec![7_u8; 32]);
    }
}
