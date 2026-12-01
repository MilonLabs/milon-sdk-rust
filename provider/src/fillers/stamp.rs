use super::{FillerControlFlow, TxFiller};
use crate::{Provider, ProviderError, TransactionRequest};
use std::time::Duration;

#[derive(Clone, Debug)]
/// Fills a request's timestamp from the current chain context.
pub struct StampFiller {
    refresh_interval: Duration,
    max_clock_skew: Duration,
}

impl Default for StampFiller {
    fn default() -> Self {
        Self {
            refresh_interval: Duration::from_secs(30),
            max_clock_skew: Duration::from_secs(20),
        }
    }
}

impl StampFiller {
    /// Creates a stamp filler with explicit cache refresh and clock-skew limits.
    #[must_use]
    pub const fn new(refresh_interval: Duration, max_clock_skew: Duration) -> Self {
        Self {
            refresh_interval,
            max_clock_skew,
        }
    }

    /// Sets the chain-context refresh interval.
    #[must_use]
    pub const fn with_refresh_interval(mut self, interval: Duration) -> Self {
        self.refresh_interval = interval;
        self
    }

    /// Sets the maximum accepted difference between local and remote clocks.
    #[must_use]
    pub const fn with_max_clock_skew(mut self, skew: Duration) -> Self {
        self.max_clock_skew = skew;
        self
    }
}

impl TxFiller for StampFiller {
    type Fillable = u64;

    fn status(&self, request: &TransactionRequest) -> FillerControlFlow {
        if request.stamp().is_some() {
            FillerControlFlow::Finished
        } else {
            FillerControlFlow::Ready
        }
    }

    fn fill_sync(&self, _request: &mut TransactionRequest) {}

    async fn prepare<P>(
        &self,
        provider: &P,
        _request: &TransactionRequest,
    ) -> Result<Self::Fillable, ProviderError>
    where
        P: Provider,
    {
        Ok(provider
            .chain_context(self.refresh_interval, self.max_clock_skew)
            .await?
            .stamp)
    }

    async fn fill(
        &self,
        stamp: Self::Fillable,
        mut request: TransactionRequest,
    ) -> Result<TransactionRequest, ProviderError> {
        request.set_stamp(stamp);
        Ok(request)
    }
}
