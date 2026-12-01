//! Static transaction fillers and their fixed-point executor.

mod chain_id;
mod identity;
mod join_fill;
mod stamp;

use crate::{Provider, ProviderError, SendableTransaction, TransactionRequest};
pub use chain_id::ChainIdFiller;
pub use identity::Identity;
pub use join_fill::JoinFill;
pub use stamp::StampFiller;
use std::{fmt::Debug, future::Future};

/// Converts a filled transaction request into a sendable transaction.
pub trait TerminalTxFiller: Clone + Send + Sync + Debug {
    /// Applies the terminal filling step to a request.
    fn fill<'a, P>(
        &'a self,
        provider: &'a P,
        request: TransactionRequest,
    ) -> impl Future<Output = Result<SendableTransaction, ProviderError>> + Send + 'a
    where
        P: Provider;
}

/// Whether a filler can currently make progress on a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillerControlFlow {
    Missing(Vec<(&'static str, Vec<&'static str>)>),
    Ready,
    Finished,
}

impl FillerControlFlow {
    /// Combines two filler states, preserving completion and aggregating missing fields.
    pub fn absorb(self, other: Self) -> Self {
        if other.is_finished() {
            return self;
        }
        if self.is_finished() {
            return other;
        }
        if other.is_ready() || self.is_ready() {
            return Self::Ready;
        }
        match (self, other) {
            (Self::Missing(mut left), Self::Missing(right)) => {
                left.extend(right);
                Self::Missing(left)
            },
            _ => unreachable!("finished and ready states were handled above"),
        }
    }

    /// Creates a state describing fields missing from a named filler.
    pub fn missing(name: &'static str, fields: Vec<&'static str>) -> Self {
        Self::Missing(vec![(name, fields)])
    }

    /// Returns whether the filler can make progress immediately.
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }

    /// Returns whether the filler has completed its work.
    pub const fn is_finished(&self) -> bool {
        matches!(self, Self::Finished)
    }
}

/// A filler that only modifies a partially populated request.
pub trait TxFiller: Clone + Send + Sync + Debug {
    type Fillable: Send + Sync + 'static;

    /// Reports whether this filler is missing fields, ready to run, or finished.
    fn status(&self, request: &TransactionRequest) -> FillerControlFlow;
    /// Applies synchronous request mutations before remote preparation.
    fn fill_sync(&self, request: &mut TransactionRequest);
    /// Prepares the value required by the asynchronous filling step.
    fn prepare<'a, P>(
        &'a self,
        provider: &'a P,
        request: &'a TransactionRequest,
    ) -> impl Future<Output = Result<Self::Fillable, ProviderError>> + Send + 'a
    where
        P: Provider;
    /// Applies the prepared value and returns the updated request.
    fn fill(
        &self,
        fillable: Self::Fillable,
        request: TransactionRequest,
    ) -> impl Future<Output = Result<TransactionRequest, ProviderError>> + Send;
}

/// Executes ordinary fillers until they reach a fixed point.
///
/// Returns an error when required fields are missing or the filler does not
/// converge within the maximum number of passes.
pub async fn fill_to_fixed_point<P, F>(
    provider: &P,
    filler: &F,
    mut request: TransactionRequest,
) -> Result<TransactionRequest, ProviderError>
where
    P: Provider,
    F: TxFiller,
{
    const MAX_PASSES: usize = 16;
    for pass in 0..MAX_PASSES {
        let status = filler.status(&request);
        if status.is_finished() {
            return Ok(request);
        }
        if !status.is_ready() {
            return Err(missing_error(status));
        }

        filler.fill_sync(&mut request);
        let fillable = filler.prepare(provider, &request).await?;
        request = filler.fill(fillable, request).await?;
        if filler.status(&request).is_finished() {
            return Ok(request);
        }
        if pass + 1 == MAX_PASSES {
            return Err(ProviderError::FillerLoop { passes: MAX_PASSES });
        }
    }
    unreachable!("fixed-point loop returns from every pass")
}

fn missing_error(status: FillerControlFlow) -> ProviderError {
    let FillerControlFlow::Missing(missing) = status else {
        return ProviderError::InvalidTransactionRequest {
            reason: "filler made no progress".to_owned(),
        };
    };
    let details = missing
        .into_iter()
        .map(|(name, fields)| format!("{name}: {}", fields.join(", ")))
        .collect::<Vec<_>>()
        .join("; ");
    ProviderError::MissingFillerFields { missing: details }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absorb_prefers_ready_and_combines_missing_fields() {
        assert_eq!(
            FillerControlFlow::missing("left", vec!["chain_id"])
                .absorb(FillerControlFlow::missing("right", vec!["stamp"])),
            FillerControlFlow::Missing(vec![("left", vec!["chain_id"]), ("right", vec!["stamp"])]),
        );
        assert!(FillerControlFlow::Finished.is_finished());
        assert!(FillerControlFlow::Ready.is_ready());
        assert!(
            FillerControlFlow::Ready
                .absorb(FillerControlFlow::Finished)
                .is_ready()
        );
    }
}
