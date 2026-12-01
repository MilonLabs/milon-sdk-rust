//! Milon invoke packets passed through tower services.

use bytes::Bytes;
use milon_rpc_types::{ApiResp, Method, Status};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestPacket {
    pub request_id: u64,
    pub method: Method,
    pub body: Bytes,
    timeout: Option<Duration>,
}

impl RequestPacket {
    /// Creates a request packet for a transport service.
    #[inline]
    pub const fn new(request_id: u64, method: Method, body: Bytes) -> Self {
        Self {
            request_id,
            method,
            body,
            timeout: None,
        }
    }

    /// Adds a per-call timeout that transports may propagate to the node.
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Returns the optional per-call timeout.
    pub const fn timeout(&self) -> Option<Duration> {
        self.timeout
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResponsePacket {
    pub request_id: u64,
    pub status: Status,
    pub body: Bytes,
    pub error: Option<ApiResp>,
}

impl ResponsePacket {
    /// Creates a response packet returned by a transport service.
    #[inline]
    pub const fn new(request_id: u64, status: Status, body: Bytes, error: Option<ApiResp>) -> Self {
        Self {
            request_id,
            status,
            body,
            error,
        }
    }
}
