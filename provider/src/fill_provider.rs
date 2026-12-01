use crate::{
    Provider, ProviderError, SendableTransaction, TransactionRequest,
    fillers::{TerminalTxFiller, TxFiller, fill_to_fixed_point},
};
use milon_primitives::TxHash;
use std::{future::Future, marker::PhantomData};

#[derive(Clone, Debug, Default)]
pub struct NoTerminal;

impl TerminalTxFiller for NoTerminal {
    /// Leaves the request unsigned and returns it as a sendable request.
    async fn fill<P: Provider>(
        &self,
        _provider: &P,
        request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        Ok(SendableTransaction::Request(request))
    }
}

/// A provider wrapper that applies transaction fillers before submission.
///
/// `F` applies intermediate transaction fields, `S` performs the terminal
/// conversion into a signed transaction, and `P` provides the underlying RPC
/// operations.
#[derive(Clone, Debug)]
pub struct FillProvider<F, S, P>
where
    F: TxFiller + 'static,
    S: TerminalTxFiller + 'static,
    P: Provider,
{
    inner: P,
    filler: F,
    terminal: S,
    _marker: PhantomData<fn() -> (F, S, P)>,
}

impl<F, S, P> FillProvider<F, S, P>
where
    F: TxFiller + 'static,
    S: TerminalTxFiller + 'static,
    P: Provider,
{
    /// Creates a fill provider from an underlying provider and two fillers.
    pub fn new(inner: P, filler: F, terminal: S) -> Self {
        Self {
            inner,
            filler,
            terminal,
            _marker: PhantomData,
        }
    }

    /// Returns a reference to the underlying provider.
    pub const fn inner(&self) -> &P {
        &self.inner
    }

    /// Returns a reference to the intermediate transaction filler.
    pub const fn filler(&self) -> &F {
        &self.filler
    }

    /// Returns a reference to the terminal transaction filler.
    pub const fn terminal(&self) -> &S {
        &self.terminal
    }

    /// Applies fillers until the request reaches a fixed point, then invokes
    /// the terminal filler.
    pub async fn fill(
        &self,
        request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        let request = fill_to_fixed_point(&self.inner, &self.filler, request).await?;
        self.terminal.fill(&self.inner, request).await
    }

    /// Fills and submits a transaction, returning its transaction hash.
    ///
    /// Returns [`ProviderError::IncompleteTransaction`] when the terminal
    /// filler does not produce a complete transaction.
    pub async fn send_transaction(
        &self,
        request: TransactionRequest,
    ) -> Result<TxHash, ProviderError> {
        match self.fill(request).await? {
            SendableTransaction::Transaction(transaction) => {
                self.inner.submit_transaction(transaction).await
            },
            SendableTransaction::Request(_) => Err(ProviderError::IncompleteTransaction),
        }
    }

    /// Marks a request as voted, fills it, and submits the resulting transaction.
    pub async fn send_voted_transaction(
        &self,
        mut request: TransactionRequest,
    ) -> Result<TxHash, ProviderError> {
        request.set_voted();
        self.send_transaction(request).await
    }
}

impl<F, S, P> FillProvider<F, S, P>
where
    F: TxFiller + 'static,
    S: TerminalTxFiller + 'static,
    P: Provider,
    Self: Clone,
{
    /// Replaces the terminal filler with a wallet or signing filler.
    ///
    /// The intermediate filler and underlying provider are retained.
    pub fn with_wallet_filler<T>(&self, wallet_filler: T) -> FillProvider<F, T, P>
    where
        T: TerminalTxFiller + 'static,
    {
        let this = self.clone();
        let Self {
            inner,
            filler,
            terminal: _,
            _marker: _,
        } = this;
        FillProvider::new(inner, filler, wallet_filler)
    }
}

impl<F, S, P> Provider for FillProvider<F, S, P>
where
    F: TxFiller + 'static,
    S: TerminalTxFiller + 'static,
    P: Provider,
{
    /// Returns the root provider from the underlying provider.
    fn root(&self) -> &crate::RootProvider {
        self.inner.root()
    }

    /// Fills and submits a transaction through this provider.
    fn send_transaction(
        &self,
        request: TransactionRequest,
    ) -> impl Future<Output = Result<TxHash, ProviderError>> + Send + '_ {
        async move { FillProvider::send_transaction(self, request).await }
    }

    /// Marks a request as voted, fills it, and submits it through this provider.
    fn send_voted_transaction(
        &self,
        request: TransactionRequest,
    ) -> impl Future<Output = Result<TxHash, ProviderError>> + Send + '_ {
        async move { FillProvider::send_voted_transaction(self, request).await }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RootProvider, fillers::Identity};
    use bytes::Bytes;
    use futures_util::future::Ready;
    use milon_primitives::{ChainId, PackedInstruction, Transaction};
    use milon_rpc_client::RpcClient;
    use milon_rpc_types::{Method, Status};
    use milon_transport::{RequestPacket, ResponsePacket, TransportError};
    use std::{
        sync::{Arc, Mutex},
        task::{Context, Poll},
    };
    use tower::Service;

    #[derive(Clone, Debug)]
    struct TestTerminal;

    impl TerminalTxFiller for TestTerminal {
        async fn fill<P: Provider>(
            &self,
            _provider: &P,
            request: TransactionRequest,
        ) -> Result<SendableTransaction, ProviderError> {
            Ok(SendableTransaction::Request(request))
        }
    }

    #[derive(Clone, Debug, Default)]
    struct VotedWalletTerminal;

    impl TerminalTxFiller for VotedWalletTerminal {
        async fn fill<P: Provider>(
            &self,
            _provider: &P,
            request: TransactionRequest,
        ) -> Result<SendableTransaction, ProviderError> {
            assert!(request.is_voted());
            Ok(SendableTransaction::Transaction(
                request.into_transaction()?,
            ))
        }
    }

    #[derive(Clone, Default)]
    struct SubmitTransport {
        submitted: Arc<Mutex<Vec<Transaction>>>,
    }

    impl Service<RequestPacket> for SubmitTransport {
        type Error = TransportError;
        type Future = Ready<Result<ResponsePacket, TransportError>>;
        type Response = ResponsePacket;

        fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, request: RequestPacket) -> Self::Future {
            assert_eq!(request.method, Method::SubmitTx);
            let transaction =
                postcard::from_bytes(&request.body).expect("decode submitted transaction");
            self.submitted
                .lock()
                .expect("submitted transaction lock")
                .push(transaction);
            futures_util::future::ready(Ok(ResponsePacket::new(
                request.request_id,
                Status::Ok,
                Bytes::from([9_u8; 32].to_vec()),
                None,
            )))
        }
    }

    fn voted_request() -> TransactionRequest {
        TransactionRequest::new(vec![PackedInstruction::from(vec![1, 2, 3])])
            .expect("valid request")
            .with_chain_id(ChainId::new(900_000_001))
            .with_stamp(456)
    }

    fn root_provider(transport: SubmitTransport) -> RootProvider {
        let client = RpcClient::builder().transport(transport, false);
        RootProvider::new(client)
    }

    #[test]
    fn with_terminal_rebinds_terminal_type() {
        fn rebind<F, S, P, T>(provider: FillProvider<F, S, P>, terminal: T) -> FillProvider<F, T, P>
        where
            F: TxFiller + 'static,
            S: TerminalTxFiller + 'static,
            P: Provider,
            T: TerminalTxFiller + 'static,
        {
            provider.with_wallet_filler(terminal)
        }

        let _ = rebind::<crate::fillers::Identity, NoTerminal, RootProvider, TestTerminal>;
    }

    #[tokio::test]
    async fn send_voted_transaction_marks_request_and_submits_terminal_transaction() {
        let transport = SubmitTransport::default();
        let submitted = Arc::clone(&transport.submitted);
        let provider = FillProvider::new(root_provider(transport), Identity, VotedWalletTerminal);

        let hash = Provider::send_voted_transaction(&provider, voted_request())
            .await
            .expect("submit voted transaction");

        assert_eq!(hash, TxHash::new([9; 32]));
        assert_eq!(
            submitted.lock().expect("submitted transaction lock").len(),
            1
        );
    }

    #[tokio::test]
    async fn send_voted_transaction_with_no_terminal_returns_incomplete_transaction() {
        let provider = FillProvider::new(
            root_provider(SubmitTransport::default()),
            Identity,
            NoTerminal,
        );

        let error = Provider::send_voted_transaction(&provider, voted_request())
            .await
            .expect_err("no terminal must leave request incomplete");

        assert!(matches!(error, ProviderError::IncompleteTransaction));
    }
}
