//! Lazy Milon RPC facade client.

mod builder;
mod call;
mod client;
mod error;

pub use builder::ClientBuilder;
pub use call::RpcCall;
pub use client::RpcClient;
pub use error::RpcClientError;
pub use milon_rpc_types::{RpcDecode, RpcEncode, SdkMethod};
