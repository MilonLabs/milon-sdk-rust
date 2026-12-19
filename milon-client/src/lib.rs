//! Typed Milon IDL bindings and dynamic instruction decoding.

pub use idl_macro::idl;
pub use milon_idl_core as idl_core;
pub use milon_idl_macro as idl_macro;
pub use milon_local_wallet as local_wallet;
pub use milon_primitives as primitives;
pub use milon_provider as provider;
pub use milon_rpc_client as client;
pub use milon_rpc_types as types;
pub use milon_transport as transport;
pub use primitives::{
    AccessRecord, AccessValue, DecodeError, PackedInstruction, Receipt, Signer, SignerRequirement,
    SimulationReceipt, TxFailure, TxHistory, TxHistoryView, TxReceipt, TxReceiptView, TxSignature,
};

pub mod endpoints;
mod error;
pub mod evidence;
/// Generated Milon IDL bindings and response decoders.
pub mod idls;
/// Typed access to the Milon indexer HTTP API.
pub mod indexer;
pub mod providers;
mod transports;
// mod wallets;

pub use error::{AppProviderError, ClientResult};
pub use idls::*;
pub use providers::{
    AccountProviderExt, AccountResolver, AccountSignerList, AccountVoteInfo, MethodProvider,
    MilonProviderBuilderExt, NATIVE_TOKEN, NATIVE_TOKEN_ADDRESS, NativeTokenProviderExt,
    RpcAccountResolver, TokenProviderExt, WalletEnabledProvider, WalletFiller,
};
#[cfg(feature = "grpc")]
pub use transports::reliable_grpc_transport;
pub use transports::{
    ClientRetryPolicy, DEFAULT_RETRY_TIMES, RPC_REQUEST_TIMEOUT, reliable_transport,
    reliable_transport_with_timeout,
};
