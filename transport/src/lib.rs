//! Tower-compatible Milon invoke transport abstraction.

mod core;
mod error;
#[cfg(feature = "grpc")]
pub mod grpc;
pub mod http;

pub use crate::core::{
    packet::{RequestPacket, ResponsePacket},
    service::{BoxTransport, BoxTransportFuture, IntoBoxTransport, Transport},
};
pub use error::TransportError;

pub(crate) fn decode_complete<'a, T>(bytes: &'a [u8]) -> Result<T, postcard::Error>
where
    T: serde::Deserialize<'a>,
{
    let (value, remainder) = postcard::take_from_bytes(bytes)?;
    if remainder.is_empty() {
        Ok(value)
    } else {
        Err(postcard::Error::SerdeDeCustom)
    }
}
