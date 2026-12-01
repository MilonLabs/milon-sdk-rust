use super::{FillerControlFlow, TxFiller};
use crate::{Provider, ProviderError, TransactionRequest};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
/// Fills a request's chain ID from the current chain context.
pub struct ChainIdFiller;

impl TxFiller for ChainIdFiller {
    type Fillable = milon_primitives::ChainId;

    fn status(&self, request: &TransactionRequest) -> FillerControlFlow {
        if request.chain_id().is_some() {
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
            .chain_context(Duration::from_secs(30), Duration::from_secs(20))
            .await?
            .chain_id)
    }

    async fn fill(
        &self,
        chain_id: Self::Fillable,
        mut request: TransactionRequest,
    ) -> Result<TransactionRequest, ProviderError> {
        request.set_chain_id(chain_id);
        Ok(request)
    }
}
