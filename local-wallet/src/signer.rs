//! Object-safe synchronous local wallet signer contract.

use crate::{SignatureAlgorithm, SignerResult};
use milon_crypto::{Address, PublicKey, signature::Signature};
use std::fmt::Debug;

/// A synchronous signing backend.
pub trait Signer: Send + Sync + Debug {
    /// Returns the address derived from this signer's public key.
    fn address(&self) -> Address;

    /// Returns this signer's public key without copying it.
    fn public_key(&self) -> &PublicKey;

    /// Returns the signature algorithm used by this signer.
    fn algorithm(&self) -> SignatureAlgorithm;

    /// Signs an arbitrary message.
    fn sign_message(&self, message: &[u8]) -> SignerResult<Signature>;
}
