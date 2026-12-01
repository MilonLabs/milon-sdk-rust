//! SDK-friendly JSON-RPC value wrappers.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawBytes(pub Vec<u8>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BytesHex(pub Vec<u8>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct B256(pub [u8; 32]);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct U64(pub u64);

impl U64 {
    #[inline]
    pub const fn into_u64(self) -> u64 {
        self.0
    }
}

impl From<u64> for U64 {
    #[inline]
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<B256> for [u8; 32] {
    #[inline]
    fn from(value: B256) -> Self {
        value.0
    }
}

impl From<[u8; 32]> for B256 {
    #[inline]
    fn from(value: [u8; 32]) -> Self {
        Self(value)
    }
}

impl From<Vec<u8>> for BytesHex {
    #[inline]
    fn from(value: Vec<u8>) -> Self {
        Self(value)
    }
}

impl From<BytesHex> for Vec<u8> {
    #[inline]
    fn from(value: BytesHex) -> Self {
        value.0
    }
}

impl From<RawBytes> for Vec<u8> {
    #[inline]
    fn from(value: RawBytes) -> Self {
        value.0
    }
}

impl crate::RpcDecode for RawBytes {
    #[inline]
    fn decode_body(body: &[u8]) -> Result<Self, postcard::Error> {
        Ok(Self(body.to_vec()))
    }
}

impl Serialize for BytesHex {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode_hex_prefixed(&self.0))
    }
}

impl<'de> Deserialize<'de> for BytesHex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        decode_hex(&value).map(Self).map_err(de::Error::custom)
    }
}

impl Serialize for B256 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            serializer.serialize_str(&encode_hex_prefixed(&self.0))
        } else {
            self.0.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for B256 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if deserializer.is_human_readable() {
            let value = String::deserialize(deserializer)?;
            let bytes = decode_hex(&value).map_err(de::Error::custom)?;
            if bytes.len() != 32 {
                return Err(de::Error::custom(format!(
                    "expected 32 bytes, got {}",
                    bytes.len()
                )));
            }
            let mut output = [0u8; 32];
            output.copy_from_slice(&bytes);
            Ok(Self(output))
        } else {
            <[u8; 32]>::deserialize(deserializer).map(Self)
        }
    }
}

fn encode_hex_prefixed(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2 + 2);
    out.push_str("0x");
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0F) as usize] as char);
    }
    out
}

fn decode_hex(input: &str) -> Result<Vec<u8>, String> {
    let input = input.strip_prefix("0x").unwrap_or(input);
    if !input.len().is_multiple_of(2) {
        return Err("hex length must be even".to_owned());
    }
    let mut out = Vec::with_capacity(input.len() / 2);
    let bytes = input.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let high = decode_nibble(bytes[index])?;
        let low = decode_nibble(bytes[index + 1])?;
        out.push((high << 4) | low);
        index += 2;
    }
    Ok(out)
}

fn decode_nibble(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(format!("invalid hex byte `{}`", byte as char)),
    }
}
