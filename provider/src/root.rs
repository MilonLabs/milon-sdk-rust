//! Root provider.

use crate::ProviderError;
use milon_primitives::{ChainHead, ChainId};
use milon_rpc_client::RpcClient;
use std::{
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, OnceCell};

#[derive(Clone, Debug)]
/// Chain metadata used to populate transaction fields.
pub struct ChainContext {
    /// The chain identifier reported by the remote chain.
    pub chain_id: ChainId,
    /// The timestamp selected for the transaction.
    pub stamp: u64,
    /// The timestamp reported by the remote chain in milliseconds.
    pub remote_timestamp_msecs: u64,
    /// Whether the local clock was used because the clocks exceeded the allowed skew.
    pub used_local_clock: bool,
}

#[derive(Debug)]
struct ChainContextState {
    head: Option<ChainHead>,
    refreshed_at: Option<Instant>,
}

#[derive(Clone, Debug)]
/// The base provider that owns the RPC client and shared chain metadata caches.
pub struct RootProvider {
    client: RpcClient,
    chain_id: Arc<OnceCell<ChainId>>,
    chain_context: Arc<Mutex<ChainContextState>>,
}

impl RootProvider {
    /// Creates a root provider backed by the supplied RPC client.
    #[inline]
    pub fn new(client: RpcClient) -> Self {
        Self {
            client,
            chain_id: Arc::new(OnceCell::new()),
            chain_context: Arc::new(Mutex::new(ChainContextState {
                head: None,
                refreshed_at: None,
            })),
        }
    }

    /// Returns the underlying RPC client.
    #[inline]
    pub const fn client(&self) -> &RpcClient {
        &self.client
    }

    pub(crate) async fn cached_chain_id(&self) -> Result<ChainId, ProviderError> {
        let chain_id = self
            .chain_id
            .get_or_try_init(|| async {
                let context = self
                    .chain_context(Duration::from_secs(30), Duration::from_secs(20))
                    .await?;
                Ok::<_, ProviderError>(context.chain_id)
            })
            .await?;
        Ok(*chain_id)
    }

    /// Retrieves chain metadata, refreshing the cached chain head when needed.
    ///
    /// The returned stamp uses the remote clock when it is within the allowed
    /// skew and falls back to the local clock otherwise.
    pub(crate) async fn chain_context(
        &self,
        refresh_interval: Duration,
        max_clock_skew: Duration,
    ) -> Result<ChainContext, ProviderError> {
        let mut state = self.chain_context.lock().await;
        let now = Instant::now();
        if state
            .refreshed_at
            .is_none_or(|refreshed_at| now.duration_since(refreshed_at) >= refresh_interval)
        {
            let head = self
                .client
                .request_noparams(milon_rpc_client::SdkMethod::ChainHead)
                .await?;
            state.head = Some(head);
            state.refreshed_at = Some(now);
        }
        let head = state.head.as_ref().ok_or(ProviderError::InvalidResponse {
            message: "chain context did not produce a chain head".to_owned(),
        })?;
        let refreshed_at = state.refreshed_at.ok_or(ProviderError::InvalidResponse {
            message: "chain context did not record refresh time".to_owned(),
        })?;
        let elapsed_msecs = now.duration_since(refreshed_at).as_millis() as u64;
        let remote_stamp = head.timestamp_msecs.saturating_add(elapsed_msecs);
        let local_stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| ProviderError::InvalidTransactionRequest {
                reason: format!("system clock before unix epoch: {error}"),
            })?
            .as_millis() as u64;
        let used_local_clock =
            local_stamp.abs_diff(remote_stamp) > max_clock_skew.as_millis() as u64;
        let stamp = if used_local_clock {
            local_stamp
        } else {
            remote_stamp
        };
        let _ = self.chain_id.set(head.chain_id);
        Ok(ChainContext {
            chain_id: head.chain_id,
            stamp,
            remote_timestamp_msecs: head.timestamp_msecs,
            used_local_clock,
        })
    }
}
