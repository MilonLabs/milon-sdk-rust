//! Ordered endpoint failover for complete Milon reads.

use crate::transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    fmt::Display,
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::{Instant, sleep, timeout_at};
use tower::{Service, ServiceExt};

pub enum Attempt<E> {
    Retry(E),
    Stop(E),
}

#[derive(Debug, thiserror::Error)]
pub enum PoolError<E> {
    #[error("endpoint operation timed out")]
    Timeout,
    #[error("endpoint operation failed: {0}")]
    Failed(E),
}

/// Retains a successful endpoint and tries the remaining peers in configured order.
pub struct EndpointPool<T> {
    endpoints: Arc<[T]>,
    selected: AtomicUsize,
}

impl<T: Clone> EndpointPool<T> {
    pub fn new(endpoints: Vec<T>) -> Result<Self, TransportError> {
        if endpoints.is_empty() {
            return Err(TransportError::Custom(
                "an endpoint pool must be nonempty".into(),
            ));
        }
        Ok(Self {
            endpoints: endpoints.into(),
            selected: AtomicUsize::new(0),
        })
    }

    /// Shares the endpoint connections with a separate rotation starting at the first peer.
    pub fn independent(&self) -> Self {
        Self {
            endpoints: self.endpoints.clone(),
            selected: AtomicUsize::new(0),
        }
    }

    /// Rotates after the failure of a long-running operation that previously connected.
    pub fn disconnected(&self, index: usize) {
        if index < self.endpoints.len() {
            let next = (index + 1) % self.endpoints.len();
            let _ =
                self.selected
                    .compare_exchange(index, next, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    pub async fn run<R, E: Display, F: Future<Output = Result<R, Attempt<E>>>>(
        &self,
        budget: Duration,
        per_endpoint: Duration,
        mut perform: impl FnMut(usize, T) -> F,
    ) -> Result<R, PoolError<E>> {
        let start = self.selected.load(Ordering::Relaxed);
        let deadline = Instant::now() + budget;
        let mut last = PoolError::Timeout;
        let count = self.endpoints.len();
        for step in 0..count {
            let index = (start + step) % count;
            let now = Instant::now();
            if now >= deadline {
                return Err(PoolError::Timeout);
            }
            let attempt_deadline = deadline.min(now + per_endpoint);
            match timeout_at(
                attempt_deadline,
                perform(index, self.endpoints[index].clone()),
            )
            .await
            {
                Ok(Ok(value)) => {
                    self.selected.store(index, Ordering::Relaxed);
                    return Ok(value);
                },
                Ok(Err(Attempt::Stop(error))) => return Err(PoolError::Failed(error)),
                Ok(Err(Attempt::Retry(error))) => {
                    tracing::debug!(endpoint = index + 1, %error, "Milon RPC endpoint failed");
                    last = PoolError::Failed(error);
                },
                Err(_) => {
                    tracing::debug!(endpoint = index + 1, "Milon RPC endpoint timed out");
                    last = PoolError::Timeout;
                },
            }
            // If this operation uses up its budget, the next one can still reach the remaining peers.
            self.disconnected(index);
            if step + 1 < count {
                timeout_at(deadline, sleep(backoff(step)))
                    .await
                    .map_err(|_| PoolError::Timeout)?;
            }
        }
        Err(last)
    }
}

fn backoff(step: usize) -> Duration {
    let cap = 125u64 << step.min(5);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Duration::from_millis(cap - u64::from(now.subsec_nanos()) % (cap / 4))
}

/// A Tower transport for single round trips. Multi-step reads should use
/// EndpointPool directly to keep the entire operation on one peer.
#[derive(Clone)]
pub struct FailoverTransport<S> {
    pool: Arc<EndpointPool<S>>,
    timeout: Duration,
}

impl<S: Clone> FailoverTransport<S> {
    pub fn new(transports: Vec<S>, timeout: Duration) -> Result<Self, TransportError> {
        Ok(Self {
            pool: Arc::new(EndpointPool::new(transports)?),
            timeout,
        })
    }
}

impl<S> Service<RequestPacket> for FailoverTransport<S>
where
    S: Service<RequestPacket, Response = ResponsePacket, Error = TransportError>
        + Clone
        + Send
        + Sync
        + 'static,
    S::Future: Send + 'static,
{
    type Error = TransportError;
    type Future = Pin<Box<dyn Future<Output = Result<ResponsePacket, TransportError>> + Send>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let pool = self.pool.clone();
        let timeout = request.timeout().unwrap_or(self.timeout).min(self.timeout);
        Box::pin(async move {
            use crate::types::{Method, Status};
            let submit = matches!(request.method, Method::SubmitTx | Method::BatchSubmitTx);
            // A timeout cannot determine whether a node already accepted a write.
            if submit {
                let index = pool.selected.load(Ordering::Relaxed);
                let result = timeout_at(
                    Instant::now() + timeout,
                    pool.endpoints[index].clone().oneshot(request.clone()),
                )
                .await;
                return result.map_err(|_| TransportError::OutcomeUnknown {
                    request_id: request.request_id,
                    method: request.method,
                    cause: "endpoint timed out".into(),
                })?;
            }
            pool.run(timeout, timeout / 2, |_, node| {
                let request = request.clone();
                async move {
                    match node.oneshot(request).await {
                        Ok(response)
                            if matches!(
                                response.status,
                                Status::Unavailable | Status::Internal | Status::Disabled
                            ) =>
                        {
                            Err(Attempt::Retry(TransportError::Unavailable(format!(
                                "node status {:?}",
                                response.status
                            ))))
                        },
                        Ok(response) => Ok(response),
                        Err(error) if crate::transports::retryable(&error) => {
                            Err(Attempt::Retry(error))
                        },
                        Err(error) => Err(Attempt::Stop(error)),
                    }
                }
            })
            .await
            .map_err(|error| match error {
                PoolError::Timeout => TransportError::Timeout,
                PoolError::Failed(error) => error,
            })
        })
    }
}
