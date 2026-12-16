//! Provider trait and built-in Milon RPC methods.

use crate::{
    AccountView, ApiFailure, B256, Block, ChainHead, EpochInfoView, EventsByTxHashRequest,
    EventsByTxHashResponse, NoParams, NodeCapabilityView, ProviderCall, ProviderError, RawBytes,
    ResourceHash, RootProvider, TransactionRequest, TxHistoryInclusionProof, TxIdentifierParam,
    ValidatorLocationView,
};
use milon_crypto::Address;
use milon_primitives::{ChainId, PackedInstruction, Transaction, TxHash};
use milon_rpc_client::SdkMethod;
use std::{future::Future, time::Duration};

pub trait Provider: Clone + Send + Sync + 'static {
    /// Returns the underlying root provider used to access the RPC client and chain-context cache.
    fn root(&self) -> &RootProvider;

    /// Builds an RPC call that retrieves the chain ID.
    ///
    /// The chain ID is extracted from the returned [`ChainHead`].
    fn get_chain_id(&self) -> ProviderCall<NoParams, ChainHead, ChainId> {
        ProviderCall::new(
            self.root().client().request_noparams(SdkMethod::ChainId),
            |chain_head: ChainHead| Ok(chain_head.chain_id),
        )
    }

    /// Retrieves the chain ID, reusing the root provider's cache for a short period.
    fn chain_id(&self) -> impl Future<Output = Result<ChainId, ProviderError>> + Send + '_ {
        async move { self.root().cached_chain_id().await }
    }

    /// Retrieves the chain context using the specified refresh interval and maximum clock skew.
    ///
    /// `refresh_interval` controls the cache refresh frequency, while `max_clock_skew` controls
    /// the allowed clock deviation.
    fn chain_context(
        &self,
        refresh_interval: Duration,
        max_clock_skew: Duration,
    ) -> impl Future<Output = Result<crate::ChainContext, ProviderError>> + Send + '_ {
        async move {
            self.root()
                .chain_context(refresh_interval, max_clock_skew)
                .await
        }
    }

    /// Sends a transaction that is missing signing or completion information.
    ///
    /// The default implementation does not make a network request and returns
    /// [`ProviderError::IncompleteTransaction`].
    fn send_transaction(
        &self,
        _request: TransactionRequest,
    ) -> impl Future<Output = Result<TxHash, ProviderError>> + Send + '_ {
        async { Err(ProviderError::IncompleteTransaction) }
    }

    /// Sends a transaction containing voting information.
    ///
    /// The default implementation does not make a network request and returns
    /// [`ProviderError::IncompleteTransaction`].
    fn send_voted_transaction(
        &self,
        _request: TransactionRequest,
    ) -> impl Future<Output = Result<TxHash, ProviderError>> + Send + '_ {
        async { Err(ProviderError::IncompleteTransaction) }
    }

    /// Builds an RPC call that retrieves the current chain head.
    fn get_chain_head(&self) -> ProviderCall<NoParams, ChainHead, ChainHead> {
        let rpc = self.root().client();
        ProviderCall::new(rpc.request_noparams(SdkMethod::ChainHead), Ok)
    }

    /// Retrieves the queried node's protocol upgrade capabilities.
    fn node_capability(&self) -> ProviderCall<NoParams, NodeCapabilityView, NodeCapabilityView> {
        let rpc = self.root().client();
        ProviderCall::new(rpc.request_noparams(SdkMethod::NodeCapability), Ok)
    }

    /// Retrieves the specified committed epoch, or the current epoch when `epoch` is `None`.
    fn get_epoch_info(
        &self,
        epoch: Option<u64>,
    ) -> ProviderCall<Option<u64>, EpochInfoView, EpochInfoView> {
        let rpc = self.root().client();
        ProviderCall::new(rpc.request(SdkMethod::GetEpochInfo, epoch), Ok)
    }

    /// Retrieves known validator locations. Nodes without a GeoIP data source return an empty list.
    fn validator_locations(
        &self,
    ) -> ProviderCall<NoParams, Vec<ValidatorLocationView>, Vec<ValidatorLocationView>> {
        let rpc = self.root().client();
        ProviderCall::new(rpc.request_noparams(SdkMethod::ValidatorLocations), Ok)
    }

    /// Submits a signed transaction and converts the raw RPC response into a transaction hash.
    ///
    /// Returns [`ProviderError::InvalidResponse`] if the response is not 32 bytes long.
    fn submit_transaction(
        &self,
        transaction: Transaction,
    ) -> ProviderCall<Transaction, RawBytes, TxHash> {
        tracing::debug!("request transaction debug: {transaction:?}");
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::SubmitTransaction, transaction),
            |hash: RawBytes| {
                let bytes: [u8; 32] =
                    hash.0
                        .try_into()
                        .map_err(|bytes: Vec<u8>| ProviderError::InvalidResponse {
                            message: format!("expected 32-byte tx hash, got {}", bytes.len()),
                        })?;
                Ok(TxHash::from(bytes))
            },
        )
    }

    /// Submits transactions in input order and preserves each item's result.
    fn batch_submit_transactions(
        &self,
        transactions: Vec<Transaction>,
    ) -> ProviderCall<
        Vec<Transaction>,
        Vec<Result<[u8; 32], ApiFailure>>,
        Vec<Result<TxHash, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchSubmitTransaction, transactions),
            |results| {
                Ok(results
                    .into_iter()
                    .map(|result| result.map(TxHash::from))
                    .collect())
            },
        )
    }

    /// Builds an RPC call that simulates a transaction and returns the resulting raw bytes.
    fn simulate_transaction(
        &self,
        transaction: Transaction,
    ) -> ProviderCall<Transaction, RawBytes, Vec<u8>> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::SimulateTransaction, transaction),
            |bytes: RawBytes| Ok(bytes.into()),
        )
    }

    /// Simulates transactions in input order and preserves each item's result bytes.
    fn batch_simulate_transactions(
        &self,
        transactions: Vec<Transaction>,
    ) -> ProviderCall<
        Vec<Transaction>,
        Vec<Result<Vec<u8>, ApiFailure>>,
        Vec<Result<Vec<u8>, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchSimulateTransaction, transactions),
            Ok,
        )
    }

    /// Builds an RPC call for a single packed view instruction.
    fn view_instruction(
        &self,
        instruction: PackedInstruction,
    ) -> ProviderCall<PackedInstruction, RawBytes, Vec<u8>> {
        ProviderCall::new(
            self.root().client().request(SdkMethod::View, instruction),
            |bytes: RawBytes| Ok(bytes.into()),
        )
    }

    /// Builds an RPC call that sends multiple view instructions through `batch_view`.
    fn view_instructions(
        &self,
        instructions: Vec<PackedInstruction>,
    ) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<u8>> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchView, instructions),
            |bytes: RawBytes| Ok(bytes.into()),
        )
    }

    /// Builds an RPC call that returns each packed view instruction's raw result or failure.
    fn batch_view(
        &self,
        instructions: Vec<PackedInstruction>,
    ) -> ProviderCall<
        Vec<PackedInstruction>,
        Vec<Result<Vec<u8>, ApiFailure>>,
        Vec<Result<Vec<u8>, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchView, instructions),
            Ok,
        )
    }

    /// Views all instructions in a transaction using the batch endpoint.
    fn view_transaction(
        &self,
        transaction: Transaction,
    ) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<u8>> {
        self.view_instructions(transaction.instructions)
    }

    /// Builds an RPC call that retrieves account state by address.
    fn get_account(&self, address: Address) -> ProviderCall<Address, AccountView, AccountView> {
        ProviderCall::new(
            self.root().client().request(SdkMethod::GetAccount, address),
            Ok,
        )
    }

    /// Retrieves account state for each address in input order.
    fn batch_get_account(
        &self,
        addresses: Vec<Address>,
    ) -> ProviderCall<
        Vec<Address>,
        Vec<Result<AccountView, ApiFailure>>,
        Vec<Result<AccountView, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetAccount, addresses),
            Ok,
        )
    }

    /// Builds an RPC call that retrieves resource contents by resource hash.
    fn get_resource(
        &self,
        resource_hash: ResourceHash,
    ) -> ProviderCall<ResourceHash, RawBytes, Vec<u8>> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetResource, resource_hash),
            |bytes: RawBytes| Ok(bytes.into()),
        )
    }

    /// Retrieves raw resource bytes for each hash in input order.
    fn batch_get_resource(
        &self,
        resource_hashes: Vec<ResourceHash>,
    ) -> ProviderCall<
        Vec<ResourceHash>,
        Vec<Result<Vec<u8>, ApiFailure>>,
        Vec<Result<Vec<u8>, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetResource, resource_hashes),
            Ok,
        )
    }

    /// Builds an RPC call that retrieves a block by height.
    fn get_block_by_height(&self, height: u64) -> ProviderCall<u64, Block, Block> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetBlockByHeight, height)
                .with_response_decoder(crate::block::decode),
            Ok,
        )
    }

    /// Retrieves the block at each height in input order.
    fn batch_get_block_by_height(
        &self,
        heights: Vec<u64>,
    ) -> ProviderCall<Vec<u64>, Vec<Result<Vec<u8>, ApiFailure>>, Vec<Result<Block, ApiFailure>>>
    {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetBlockByHeight, heights),
            crate::block::decode_batch,
        )
    }

    /// Builds an RPC call that retrieves transaction contents by transaction hash.
    fn get_transaction_by_hash(
        &self,
        tx_hash: TxHash,
    ) -> ProviderCall<TxIdentifierParam, RawBytes, Vec<u8>> {
        self.get_transaction_by_identifier(TxIdentifierParam::from_hash(tx_hash.to_bytes()))
    }

    /// Retrieves raw transaction history bytes by hash or transaction ID.
    fn get_transaction_by_identifier(
        &self,
        identifier: TxIdentifierParam,
    ) -> ProviderCall<TxIdentifierParam, RawBytes, Vec<u8>> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetTransactionByHash, identifier),
            |bytes: RawBytes| Ok(bytes.into()),
        )
    }

    /// Retrieves transaction histories by hash or transaction ID in input order.
    fn batch_get_transaction_by_hash(
        &self,
        identifiers: Vec<TxIdentifierParam>,
    ) -> ProviderCall<
        Vec<TxIdentifierParam>,
        RawBytes,
        Vec<Result<crate::DecodedTransactionHistory, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetTransactionByHash, identifiers),
            |bytes: RawBytes| {
                crate::transaction_history::decode_batch_transaction_histories(
                    &bytes.0,
                    &crate::transaction_history::TransactionHistoryDecoder,
                )
            },
        )
    }

    /// Builds an RPC call that retrieves a transaction history Merkle inclusion proof.
    fn get_transaction_history_proof(
        &self,
        tx_hash: TxHash,
    ) -> ProviderCall<TxIdentifierParam, RawBytes, TxHistoryInclusionProof> {
        self.get_transaction_history_proof_by_identifier(TxIdentifierParam::from_hash(
            tx_hash.to_bytes(),
        ))
    }

    /// Retrieves a transaction history inclusion proof by hash or transaction ID.
    fn get_transaction_history_proof_by_identifier(
        &self,
        identifier: TxIdentifierParam,
    ) -> ProviderCall<TxIdentifierParam, RawBytes, TxHistoryInclusionProof> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetTransactionHistoryProof, identifier),
            |bytes: RawBytes| crate::block::decode_proof(&bytes.0).map_err(ProviderError::Decode),
        )
    }

    /// Retrieves proofs for hashes or transaction IDs in input order.
    fn batch_get_transaction_history_proof(
        &self,
        identifiers: Vec<TxIdentifierParam>,
    ) -> ProviderCall<
        Vec<TxIdentifierParam>,
        Vec<Result<TxHistoryInclusionProof, ApiFailure>>,
        Vec<Result<TxHistoryInclusionProof, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetTransactionHistoryProof, identifiers)
                .with_response_decoder(crate::block::decode_batch_proofs),
            Ok,
        )
    }

    /// Builds an RPC call that resolves a resource hash to its storage path.
    fn get_resource_path_by_hash(
        &self,
        resource_hash: ResourceHash,
    ) -> ProviderCall<ResourceHash, RawBytes, String> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetResourcePathByHash, resource_hash),
            |bytes: RawBytes| {
                serde_json::from_slice(&bytes.0).map_err(|error| ProviderError::InvalidResponse {
                    message: format!("invalid resource path response: {error}"),
                })
            },
        )
    }

    /// Builds an RPC call that resolves multiple resource hashes to storage paths.
    fn batch_get_resource_path_by_hash(
        &self,
        resource_hashes: Vec<ResourceHash>,
    ) -> ProviderCall<Vec<ResourceHash>, RawBytes, Vec<(ResourceHash, Result<String, String>)>>
    {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetResourcePathByHash, resource_hashes),
            |bytes: RawBytes| {
                serde_json::from_slice(&bytes.0).map_err(|error| ProviderError::InvalidResponse {
                    message: format!("invalid resource paths response: {error}"),
                })
            },
        )
    }

    /// Builds an RPC call that retrieves one raw access value by blob hash.
    fn get_access_value(
        &self,
        blob_hash: B256,
    ) -> ProviderCall<B256, RawBytes, (B256, Option<Vec<u8>>)> {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::GetAccessValue, blob_hash),
            |bytes: RawBytes| postcard::from_bytes(&bytes.0).map_err(ProviderError::Decode),
        )
    }

    /// Retrieves raw access values for blob hashes in input order.
    fn batch_get_access_value(
        &self,
        blob_hashes: Vec<B256>,
    ) -> ProviderCall<
        Vec<B256>,
        Vec<Result<(B256, Option<Vec<u8>>), ApiFailure>>,
        Vec<Result<(B256, Option<Vec<u8>>), ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetAccessValue, blob_hashes),
            Ok,
        )
    }

    /// Builds an RPC call that retrieves events by transaction hash without a type filter.
    fn events_by_tx_hash(
        &self,
        tx_hash: TxHash,
    ) -> ProviderCall<EventsByTxHashRequest, EventsByTxHashResponse, EventsByTxHashResponse> {
        self.events_by_tx_hash_with_filter(tx_hash, None)
    }

    /// Builds an RPC call that retrieves events by transaction hash with an optional type-tag
    /// filter.
    ///
    /// When `type_tag_filter` is [`Some`], only events matching that type tag are returned.
    fn events_by_tx_hash_with_filter(
        &self,
        tx_hash: TxHash,
        type_tag_filter: Option<u64>,
    ) -> ProviderCall<EventsByTxHashRequest, EventsByTxHashResponse, EventsByTxHashResponse> {
        let request = EventsByTxHashRequest {
            tx_hash,
            type_tag_filter,
        };
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::EventsByTxHash, request),
            Ok,
        )
    }

    /// Retrieves matching events for requests in input order.
    fn batch_events_by_tx_hash(
        &self,
        requests: Vec<EventsByTxHashRequest>,
    ) -> ProviderCall<
        Vec<EventsByTxHashRequest>,
        Vec<Result<EventsByTxHashResponse, ApiFailure>>,
        Vec<Result<EventsByTxHashResponse, ApiFailure>>,
    > {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchEventsByTxHash, requests),
            Ok,
        )
    }
}
