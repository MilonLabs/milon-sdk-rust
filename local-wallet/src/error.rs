//! Error types returned by the local wallet.

use milon_crypto::Address;
use thiserror::Error;

/// A failure while inspecting or using a signer.
#[derive(Debug, Error)]
pub enum SignerError {
    /// No BLS signatures were supplied to the aggregator.
    #[error("cannot build an aggregate BLS signature from no signatures")]
    EmptyBlsSignatureAggregation,

    /// The requested algorithm differs from the signer's key algorithm.
    #[error("signer algorithm does not match its public key")]
    AlgorithmMismatch,

    /// The signer backend does not implement the requested operation.
    #[error("signer operation is unsupported")]
    UnsupportedOperation,

    /// The underlying cryptographic operation failed.
    #[error(transparent)]
    Crypto(#[from] milon_crypto::error::Error),
}

/// A signer operation result.
pub type SignerResult<T> = std::result::Result<T, SignerError>;

/// A failure while constructing or using a local signer.
#[derive(Debug, Error)]
pub enum WalletError {
    /// An App-reserved address cannot own a locally managed multisignature account.
    #[error("App-reserved address cannot own a multisignature account: {0}")]
    AppReservedAddress(Address),

    /// The requested account is not registered in this wallet.
    #[error("unknown wallet account: {0}")]
    UnknownAccount(Address),

    /// The default account is multisignature and has no single owner public key.
    #[error("default wallet account is not a single-signer account: {0}")]
    DefaultAccountNotSingleSigner(Address),

    /// A voted transaction needs an account whose multisignature authorization can collect votes.
    #[error("voted transaction requires a multisignature account: {0}")]
    VotedTransactionRequiresMultisig(Address),

    /// The account owner is already registered in this wallet.
    #[error("duplicate wallet account: {0}")]
    DuplicateAccount(Address),

    /// An account owner appears more than once in one signing plan.
    #[error("duplicate transaction authorization: {0}")]
    DuplicateAuthorization(Address),

    /// The plan does not authorize its declared payer.
    #[error("missing payer authorization: {0}")]
    MissingPayerAuthorization(Address),

    /// An instruction payer does not authorize any instructions.
    #[error("invalid payer authorization: {0}")]
    InvalidPayerAuthorization(Address),

    /// The transaction's explicit payer differs from the signing plan.
    #[error("transaction payer does not match signing plan: {0}")]
    TransactionPayerMismatch(Address),

    /// Existing signatures bind the transaction to its current default payer.
    #[error("cannot change the default payer of a signed transaction")]
    SignedTransactionPayerChange,

    /// An account authorization contains neither instruction nor payment bits.
    #[error("empty transaction authorization: {0}")]
    EmptyAuthorization(Address),

    /// An instruction index cannot be represented or is absent from the transaction.
    #[error("invalid instruction index: {0}")]
    InvalidInstructionIndex(u8),

    /// The transaction already contains a signature for this owner.
    #[error("transaction already signed by: {0}")]
    TransactionAlreadySigned(Address),

    /// The transaction already contains a payer authorization from this owner.
    #[error("transaction already has payer authorization from: {0}")]
    TransactionAlreadyHasPayer(Address),

    /// A multisignature bitmap slot is assigned more than once.
    #[error("duplicate multisignature slot: {0}")]
    DuplicateSlot(u8),

    /// A multisignature bitmap slot is outside the supported range.
    #[error("invalid multisignature slot: {0}")]
    InvalidSlot(u8),

    /// A multisignature bitmap slot weight is zero.
    #[error("invalid multisignature slot weight: {0}")]
    InvalidSlotWeight(u8),

    /// Combined signer weights exceed the on-chain maximum.
    #[error("multisignature total weight {0} exceeds maximum 255")]
    WeightSumExceeded(u16),

    /// An authorization has no corresponding chain account query result.
    #[error("missing chain account resolution for authorization: {0}")]
    MissingAccountResolution(Address),

    /// A locally registered multisignature account is absent on chain.
    #[error("on-chain multisignature account does not exist: {0}")]
    MissingMultisigAccount(Address),

    /// Chain account metadata is internally inconsistent.
    #[error("invalid on-chain signer snapshot for account: {0}")]
    InvalidAccountSnapshot(Address),

    /// Locally controlled chain signers cannot satisfy the current threshold.
    #[error(
        "local signer weight {available} cannot satisfy on-chain threshold {threshold} for account: {owner}"
    )]
    InsufficientSignerWeight {
        /// Account owner whose signer set was evaluated.
        owner: Address,
        /// Total weight available from local signers.
        available: u16,
        /// Weight required by the on-chain account.
        threshold: u8,
    },

    /// A multisignature weight threshold cannot be satisfied by its signer set.
    #[error("invalid multisignature threshold {threshold} for total weight {total_weight}")]
    InvalidThreshold {
        /// Requested signing threshold.
        threshold: u8,
        /// Total weight of all configured slots.
        total_weight: u16,
    },

    /// The BIP39 mnemonic is invalid or fails its checksum.
    #[error("invalid mnemonic")]
    InvalidMnemonic,

    /// The BIP32 derivation path is malformed or out of range.
    #[error("invalid derivation path: {0}")]
    InvalidDerivationPath(String),

    /// The underlying signer operation failed.
    #[error(transparent)]
    Signer(#[from] SignerError),
}

/// A local wallet operation result.
pub type Result<T> = std::result::Result<T, WalletError>;

impl From<bip39::Error> for WalletError {
    fn from(_: bip39::Error) -> Self {
        Self::InvalidMnemonic
    }
}

impl From<near_slip10::Error> for WalletError {
    fn from(error: near_slip10::Error) -> Self {
        Self::InvalidDerivationPath(error.to_string())
    }
}
