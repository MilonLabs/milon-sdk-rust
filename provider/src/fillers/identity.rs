use super::{FillerControlFlow, TxFiller};
use crate::{Provider, ProviderError, TransactionRequest};

#[derive(Clone, Copy, Debug, Default)]
/// A no-op filler that leaves the request unchanged.
pub struct Identity;

impl TxFiller for Identity {
    type Fillable = ();

    fn status(&self, _request: &TransactionRequest) -> FillerControlFlow {
        FillerControlFlow::Finished
    }

    fn fill_sync(&self, _request: &mut TransactionRequest) {}

    async fn prepare<P>(
        &self,
        _provider: &P,
        _request: &TransactionRequest,
    ) -> Result<Self::Fillable, ProviderError>
    where
        P: Provider,
    {
        Ok(())
    }

    async fn fill(
        &self,
        _fillable: Self::Fillable,
        request: TransactionRequest,
    ) -> Result<TransactionRequest, ProviderError> {
        Ok(request)
    }
}
