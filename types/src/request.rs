//! JSON-RPC request envelope.

use crate::Id;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JsonRpcVersion;

impl Serialize for JsonRpcVersion {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("2.0")
    }
}

impl<'de> Deserialize<'de> for JsonRpcVersion {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        if value == "2.0" {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom(format!(
                "unsupported jsonrpc version `{value}`"
            )))
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Request<P> {
    pub jsonrpc: JsonRpcVersion,
    pub method: Cow<'static, str>,
    pub params: P,
    pub id: Id,
}

impl<P> Request<P> {
    #[inline]
    pub const fn new(method: Cow<'static, str>, params: P, id: Id) -> Self {
        Self {
            jsonrpc: JsonRpcVersion,
            method,
            params,
            id,
        }
    }
}
