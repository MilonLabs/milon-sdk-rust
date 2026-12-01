//! Local private-key wallet implementing the Milon signer contracts.

mod account;
mod aggregator;
mod algorithm;
mod derivation;
mod error;
mod local_signer;
mod mnemonic;
mod plan;
mod signer;
mod wallet;

/// Compatibility namespace for the transaction signer address wire type.
pub mod address {
    pub use milon_primitives::Signer;
}

pub use account::{MultisigAccount, MultisigSlot};
pub use address::Signer as SignerAddress;
pub use aggregator::BlsSignatureAggregator;
pub use algorithm::SignatureAlgorithm;
pub use derivation::{DerivationPath, MILON_CLASSICAL_SUBPATH, MILON_COIN_TYPE, MILON_PQ_SUBPATH};
pub use error::{Result, SignerError, SignerResult, WalletError};
pub use local_signer::LocalSigner;
pub use milon_primitives::{AccountAuthorization, SigningPlan};
pub use mnemonic::{Mnemonic, WordCount};
pub use plan::{AccountSigner, AccountSigners, PreparedSigningPlan, SigningPlanInput};
pub use signer::Signer;
pub use wallet::LocalWallet;

#[cfg(test)]
mod tests {
    use crate::{SignatureAlgorithm, Signer, SignerError};

    #[test]
    fn signature_algorithm_all_lists_every_supported_algorithm() {
        assert_eq!(SignatureAlgorithm::ALL, [
            SignatureAlgorithm::Ed25519,
            SignatureAlgorithm::Secp256k1,
            SignatureAlgorithm::Bls12381,
            SignatureAlgorithm::FnDsa512,
        ]);
    }

    #[test]
    fn signer_trait_is_object_safe() {
        let signer: Option<&dyn Signer> = None;

        assert!(signer.is_none());
    }

    #[test]
    fn crypto_errors_are_transparently_wrapped() {
        let crypto_error = milon_crypto::error::Error::InvalidSignature;
        let signer_error = SignerError::from(crypto_error);

        assert_eq!(signer_error.to_string(), "Invalid signature");
    }
}
