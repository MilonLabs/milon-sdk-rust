//! Encodes and decodes SDK RPC bodies with postcard.

use bytes::Bytes;

pub trait RpcEncode {
    fn encode_body(self) -> Result<Bytes, postcard::Error>;
}

impl<T> RpcEncode for T
where
    T: serde::Serialize,
{
    #[inline]
    fn encode_body(self) -> Result<Bytes, postcard::Error> {
        postcard::to_allocvec(&self).map(Bytes::from)
    }
}

pub trait RpcDecode: Sized {
    fn decode_body(body: &[u8]) -> Result<Self, postcard::Error>;
}

impl<T> RpcDecode for T
where
    T: serde::de::DeserializeOwned,
{
    #[inline]
    fn decode_body(body: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(body)
    }
}
