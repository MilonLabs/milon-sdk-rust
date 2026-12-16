//! Milon provider API built on top of RpcClient.

mod block;
mod builder;
mod call;
mod error;
mod fill_provider;
pub mod fillers;
mod layer;
mod provider;
mod provider_impl;
mod request;
mod root;
mod transaction_history;
mod transaction_history_ext;
pub mod view;

pub use builder::{ProviderBuilder, RecommendedFillers};
pub use call::ProviderCall;
pub use error::ProviderError;
pub use fill_provider::{FillProvider, NoTerminal};
pub use fillers::{FillerControlFlow, JoinFill, TerminalTxFiller, TxFiller};
pub use layer::{Identity, ProviderLayer, Stack};
pub use milon_primitives::{
    AccountAuthorization, AccountSignerView, AccountView, Block, ChainHead, EpochInfoView,
    EpochValidatorView, EventEntry, EventsByTxHashRequest, EventsByTxHashResponse,
    NodeCapabilityView, ResourceHash, SignerIdentity, SigningPlan, TransactionHistory,
    TransactionReceipt, TxHistory, TxHistoryInclusionProof, TxHistoryView, TxReceipt,
    TxReceiptView, TxSignature, TxUnknownCount, ValidatorLocationView,
};
pub use milon_rpc_types::{
    ApiFailure, B256, BytesHex, NoParams, RawBytes, TxHashParam, TxIdentifierParam, U64,
};
pub use provider::Provider;
pub use request::{SendableTransaction, TransactionRequest};
pub use root::{ChainContext, RootProvider};
pub use transaction_history_ext::TransactionHistoryProviderExt;
pub use view::{DynMulticall, IdlProviderExt, MulticallMethod, MulticallMethods};

pub type ViewResult<T> = Result<T, ApiFailure>;
/// Transaction history decoded with the SDK's official application IDLs.
pub type DecodedTransactionHistory =
    milon_primitives::TxHistory<milon_idl_core::DecodedResource, milon_idl_core::DecodedEvent>;
