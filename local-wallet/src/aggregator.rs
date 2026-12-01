//! Streaming aggregation of BLS12-381 signatures.

use crate::{SignerError, SignerResult};
use blst::min_pk::{AggregateSignature, Signature as BlsSignature};
use milon_crypto::signature::Signature;

/// Accumulates BLS12-381 signatures into one aggregate signature.
#[derive(Default)]
pub struct BlsSignatureAggregator {
    signatures: Vec<BlsSignature>,
}

impl BlsSignatureAggregator {
    /// Creates an empty BLS signature aggregator.
    pub const fn new() -> Self {
        Self {
            signatures: Vec::new(),
        }
    }

    /// Adds one BLS12-381 signature after validating its encoding and group membership.
    pub fn add_signature(&mut self, signature: &Signature) -> SignerResult<()> {
        let Signature::BLS12381(_) = signature else {
            return Err(SignerError::AlgorithmMismatch);
        };
        let parsed = BlsSignature::from_bytes(signature.as_bytes())
            .map_err(|error| SignerError::Crypto(milon_crypto::error::Error::from(error)))?;
        parsed
            .validate(true)
            .map_err(|error| SignerError::Crypto(milon_crypto::error::Error::from(error)))?;
        self.signatures.push(parsed);
        Ok(())
    }

    /// Returns the number of signatures currently accumulated.
    pub const fn len(&self) -> usize {
        self.signatures.len()
    }

    /// Returns whether no signatures have been accumulated.
    pub const fn is_empty(&self) -> bool {
        self.signatures.is_empty()
    }

    /// Consumes the aggregator and returns one BLS12-381 aggregate signature.
    pub fn build(self) -> SignerResult<Signature> {
        if self.signatures.is_empty() {
            return Err(SignerError::EmptyBlsSignatureAggregation);
        }
        let references = self.signatures.iter().collect::<Vec<_>>();
        let aggregate = AggregateSignature::aggregate(&references, true)
            .map_err(|error| SignerError::Crypto(milon_crypto::error::Error::from(error)))?;
        Ok(Signature::from(&aggregate.to_signature()))
    }

    /// Removes all accumulated signatures while retaining the allocation for reuse.
    pub fn reset(&mut self) {
        self.signatures.clear();
    }
}
