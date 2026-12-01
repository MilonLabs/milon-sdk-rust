//! Transaction history provider methods with caller-supplied dynamic decoders.

use crate::{ApiFailure, Provider, ProviderCall, RawBytes, TxIdentifierParam};
use milon_primitives::{ResponseDecoder, TxHistory};
use milon_rpc_client::SdkMethod;
use std::fmt::Display;

/// Extension methods for decoding transaction history values from custom IDLs.
pub trait TransactionHistoryProviderExt: Provider {
    /// Retrieves transaction histories using the supplied resource and event decoder.
    fn batch_get_transaction_by_hash_with_decoder<Decoder>(
        &self,
        identifiers: Vec<TxIdentifierParam>,
        decoder: Decoder,
    ) -> ProviderCall<
        Vec<TxIdentifierParam>,
        RawBytes,
        Vec<Result<TxHistory<Decoder::Resource, Decoder::Event>, ApiFailure>>,
    >
    where
        Decoder: ResponseDecoder + Send + 'static,
        Decoder::Resource: Send + 'static,
        Decoder::Event: Send + 'static,
        Decoder::Error: Display,
    {
        ProviderCall::new(
            self.root()
                .client()
                .request(SdkMethod::BatchGetTransactionByHash, identifiers),
            move |bytes: RawBytes| {
                crate::transaction_history::decode_batch_transaction_histories(&bytes.0, &decoder)
            },
        )
    }
}

impl<P> TransactionHistoryProviderExt for P where P: Provider {}
