use super::{FillerControlFlow, TxFiller};
use crate::{Provider, ProviderError, TransactionRequest};

/// A statically typed composition of two ordinary fillers.
#[derive(Clone, Debug)]
pub struct JoinFill<L, R> {
    left: L,
    right: R,
}

impl<L, R> JoinFill<L, R> {
    /// Creates a composite filler from two fillers.
    pub const fn new(left: L, right: R) -> Self {
        Self { left, right }
    }

    /// Returns the left filler.
    pub const fn left(&self) -> &L {
        &self.left
    }

    /// Returns the right filler.
    pub const fn right(&self) -> &R {
        &self.right
    }
}

impl<L, R> TxFiller for JoinFill<L, R>
where
    L: TxFiller,
    R: TxFiller,
{
    type Fillable = (Option<L::Fillable>, Option<R::Fillable>);

    fn status(&self, request: &TransactionRequest) -> FillerControlFlow {
        self.left.status(request).absorb(self.right.status(request))
    }

    fn fill_sync(&self, request: &mut TransactionRequest) {
        self.left.fill_sync(request);
        self.right.fill_sync(request);
    }

    async fn prepare<P>(
        &self,
        provider: &P,
        request: &TransactionRequest,
    ) -> Result<Self::Fillable, ProviderError>
    where
        P: Provider,
    {
        let left = async {
            if self.left.status(request).is_ready() {
                self.left.prepare(provider, request).await.map(Some)
            } else {
                Ok(None)
            }
        };
        let right = async {
            if self.right.status(request).is_ready() {
                self.right.prepare(provider, request).await.map(Some)
            } else {
                Ok(None)
            }
        };
        tokio::try_join!(left, right)
    }

    async fn fill(
        &self,
        fillable: Self::Fillable,
        mut request: TransactionRequest,
    ) -> Result<TransactionRequest, ProviderError> {
        if let Some(fillable) = fillable.0 {
            request = self.left.fill(fillable, request).await?;
        }
        if let Some(fillable) = fillable.1 {
            request = self.right.fill(fillable, request).await?;
        }
        Ok(request)
    }
}
