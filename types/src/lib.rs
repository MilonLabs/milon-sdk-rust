//! Milon SDK RPC encoding traits, methods, and wire-friendly value types.
//!
//! The JSON-RPC 2.0 objects in this crate are facade types only. They do not
//! represent the chain node's RPC endpoint, which uses Milon invoke envelopes
//! with postcard bodies.

mod codec;
mod error;
mod id;
mod method;
mod params;
mod request;
mod response;
mod value;
mod wire;

pub use codec::{RpcDecode, RpcEncode};
pub use error::ErrorObject;
pub use id::Id;
pub use method::SdkMethod;
pub use params::{NoParams, TxHashParam, TxIdentifierParam};
pub use request::{JsonRpcVersion, Request};
pub use response::{Response, ResponsePayload};
pub use value::{B256, BytesHex, RawBytes, U64};
pub use wire::{ApiFailure, ApiResp, InvokeRequest, InvokeResponse, MIME_POSTCARD, Method, Status};
