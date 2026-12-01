//! Generic tonic unary client for postcard-encoded request frames.

use super::{PostcardCodec, RawFrame};
use http::uri::PathAndQuery;
use serde::Serialize;
use tonic::{Request, Response, Status, client::Grpc, transport::Channel};

const BUFFER_SIZE: usize = 64 * 1024;
const YIELD_THRESHOLD: usize = 256 * 1024;

/// Sends postcard-encoded unary calls to a Milon gRPC service path.
#[derive(Debug, Clone)]
pub struct RawUnaryClient {
    inner: Grpc<Channel>,
    max_message_bytes: usize,
}

impl RawUnaryClient {
    /// Creates a client over an existing tonic channel.
    pub fn new(channel: Channel, max_message_bytes: usize) -> Self {
        let inner = Grpc::new(channel)
            .max_encoding_message_size(max_message_bytes)
            .max_decoding_message_size(max_message_bytes);
        Self {
            inner,
            max_message_bytes,
        }
    }

    /// Sends one postcard request and returns its opaque postcard response frame.
    pub async fn unary<T>(
        &mut self,
        request: Request<T>,
        path: &'static str,
    ) -> Result<Response<RawFrame>, Status>
    where
        T: Serialize + Send + Sync + 'static,
    {
        self.inner
            .ready()
            .await
            .map_err(|error| Status::unavailable(format!("grpc client not ready: {error}")))?;
        self.inner
            .unary(
                request,
                PathAndQuery::from_static(path),
                PostcardCodec::<T>::new(BUFFER_SIZE, YIELD_THRESHOLD),
            )
            .await
    }

    /// Returns the maximum encoded or decoded gRPC message size.
    pub const fn max_message_bytes(&self) -> usize {
        self.max_message_bytes
    }
}
