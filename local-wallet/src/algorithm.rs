//! Signature algorithm identifiers supported by local wallet signers.

/// A cryptographic algorithm available to a signer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignatureAlgorithm {
    /// Ed25519 signatures.
    Ed25519,
    /// Recoverable secp256k1 signatures.
    Secp256k1,
    /// BLS12-381 signatures.
    Bls12381,
    /// FN-DSA-512 signatures.
    FnDsa512,
}

impl SignatureAlgorithm {
    /// Every signature algorithm recognized by the SDK.
    pub const ALL: [Self; 4] = [
        Self::Ed25519,
        Self::Secp256k1,
        Self::Bls12381,
        Self::FnDsa512,
    ];
}
