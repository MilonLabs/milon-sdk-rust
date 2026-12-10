//! Account signer identities and their Postcard wire representation.

use milon_crypto::{
    PublicKey,
    publickey::{
        PublicKeyBytesBls12381, PublicKeyBytesEd25519, PublicKeyBytesFnDsa512,
        PublicKeyBytesSecp256k1,
    },
};
use serde::{Deserialize, Serialize};

/// An on-chain signer identity. Variant order defines the node's Postcard tags.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignerIdentity {
    Secp256k1(PublicKeyBytesSecp256k1),
    Ed25519(PublicKeyBytesEd25519),
    Bls12381(PublicKeyBytesBls12381),
    FnDsa512(PublicKeyBytesFnDsa512),
}

impl SignerIdentity {
    /// Returns the cryptographic public key for a key-backed identity.
    pub const fn public_key(&self) -> PublicKey {
        match self {
            Self::Secp256k1(key) => PublicKey::SECP256K1(*key),
            Self::Ed25519(key) => PublicKey::ED25519(*key),
            Self::Bls12381(key) => PublicKey::BLS12381(*key),
            Self::FnDsa512(key) => PublicKey::FN_DSA512(*key),
        }
    }
}

impl From<PublicKey> for SignerIdentity {
    fn from(key: PublicKey) -> Self {
        match key {
            PublicKey::SECP256K1(key) => Self::Secp256k1(key),
            PublicKey::ED25519(key) => Self::Ed25519(key),
            PublicKey::BLS12381(key) => Self::Bls12381(key),
            PublicKey::FN_DSA512(key) => Self::FnDsa512(key),
        }
    }
}
