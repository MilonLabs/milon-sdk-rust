//! JSON-RPC response envelope.

use crate::{ErrorObject, Id, JsonRpcVersion};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Response<R> {
    pub jsonrpc: JsonRpcVersion,
    pub id: Id,
    #[serde(flatten)]
    pub payload: ResponsePayload<R>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum ResponsePayload<R> {
    Success { result: R },
    Failure { error: ErrorObject },
}
