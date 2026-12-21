//! Errors returned by application provider conveniences.

use milon_crypto::Address;
use milon_primitives::TxHash;
use milon_provider::ProviderError;
use std::time::SystemTimeError;
use thiserror::Error;

#[derive(Debug, Error)]
/// Errors returned by the Milon client provider extensions.
pub enum AppProviderError {
    /// An error returned by the underlying provider.
    #[error(transparent)]
    Provider(#[from] ProviderError),
    /// An error returned while signing with the local wallet.
    #[error(transparent)]
    Wallet(#[from] milon_local_wallet::WalletError),
    /// An error while packing or decoding an IDL value.
    #[error(transparent)]
    Idl(#[from] milon_idl_core::Error),
    /// A credential ID was not a Base58-encoded 16-byte identifier.
    #[error("expected a Base58-encoded 16-byte credential ID")]
    InvalidCredentialId,
    /// The local system timestamp could not be read.
    #[error("local timestamp is unavailable: {0}")]
    LocalTimestamp(#[from] SystemTimeError),
    /// The local timestamp cannot be represented as a `u64` millisecond value.
    #[error("local timestamp exceeds u64 milliseconds")]
    TimestampOverflow,
    /// The signer and weight arrays have different lengths.
    #[error("weights length {weights} does not match signer count {signers}")]
    SignerWeightMismatch {
        /// Number of supplied signers.
        signers: usize,
        /// Number of supplied weights.
        weights: usize,
    },
    /// The account signer lookup returned an application error.
    #[error("account signer lookup failed for {owner}: code {code:?}: {message}")]
    AccountSignerLookup {
        /// Account owner whose signer set was requested.
        owner: Address,
        /// Application error code returned by the node.
        code: Option<u16>,
        /// Human-readable error message returned by the node.
        message: String,
    },
    /// The number of batch signer results does not match the requested owners.
    #[error("account signer batch returned {actual} results for {expected} owners")]
    AccountSignerBatchLength {
        /// Number of owners requested.
        expected: usize,
        /// Number of signer results returned.
        actual: usize,
    },
    /// The source transaction could not be decoded as transaction history.
    #[error("source transaction could not be decoded: {0}")]
    TransactionDecode(#[from] milon_primitives::DecodeError<milon_idl_core::Error>),
    /// The source transaction does not contain the requested vote proposal.
    #[error("vote proposal not found in source transaction {tx_hash}")]
    VoteProposalNotFound {
        /// Source transaction containing the proposal.
        tx_hash: TxHash,
    },
}

/// Result type used by the Milon client provider extensions.
pub type ClientResult<T> = Result<T, AppProviderError>;
