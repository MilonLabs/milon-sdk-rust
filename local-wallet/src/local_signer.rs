//! In-memory signer backed by a local private key.

use crate::{
    DerivationPath, Mnemonic, Result, SignatureAlgorithm, Signer, SignerError, SignerResult,
    derivation,
};
use milon_crypto::{Address, PublicKey, secretkey::SecretKey, signature::Signature};
use std::fmt;

/// A signer that keeps its private key in process memory.
pub struct LocalSigner {
    secret_key: SecretKey,
    public_key: PublicKey,
    address: Address,
    algorithm: SignatureAlgorithm,
}

impl LocalSigner {
    /// Creates a local signer with a newly generated private key.
    pub fn random(algorithm: SignatureAlgorithm) -> Result<Self> {
        let secret_key = match algorithm {
            SignatureAlgorithm::Ed25519 | SignatureAlgorithm::Bls12381 => SecretKey::new_pure(),
            SignatureAlgorithm::Secp256k1 => SecretKey::new(),
            SignatureAlgorithm::FnDsa512 => SecretKey::new_fn_dsa512(),
        };
        Self::from_secret_key(secret_key, algorithm)
    }

    /// Creates a local signer from an existing private key.
    pub fn from_secret_key(secret_key: SecretKey, algorithm: SignatureAlgorithm) -> Result<Self> {
        let (secret_key, public_key) = match (secret_key, algorithm) {
            (secret_key @ SecretKey::Classical(_), SignatureAlgorithm::Ed25519) => {
                let public_key = secret_key.ed25519_public();
                (secret_key, public_key)
            },
            (secret_key @ SecretKey::Classical(_), SignatureAlgorithm::Secp256k1) => {
                let secret_key =
                    SecretKey::from_bytes_secp(secret_key.as_bytes()).map_err(SignerError::from)?;
                let public_key = secret_key.secp256k1_public().map_err(SignerError::from)?;
                (secret_key, public_key)
            },
            (secret_key @ SecretKey::Classical(_), SignatureAlgorithm::Bls12381) => {
                let public_key = secret_key.bls12381_public();
                (secret_key, public_key)
            },
            (secret_key @ SecretKey::FnDsa512(_), SignatureAlgorithm::FnDsa512) => {
                let public_key = secret_key.fn_dsa512_public().map_err(SignerError::from)?;
                (secret_key, public_key)
            },
            _ => return Err(SignerError::AlgorithmMismatch.into()),
        };
        let address = Address::from_public_key(&public_key);

        Ok(Self {
            secret_key,
            public_key,
            address,
            algorithm,
        })
    }

    /// Derives a signer from a mnemonic using Milon's default path for the algorithm.
    pub fn from_mnemonic(
        mnemonic: &Mnemonic,
        passphrase: &str,
        account: u32,
        algorithm: SignatureAlgorithm,
    ) -> Result<Self> {
        let path = match algorithm {
            SignatureAlgorithm::FnDsa512 => DerivationPath::milon_pq(account)?,
            SignatureAlgorithm::Ed25519
            | SignatureAlgorithm::Secp256k1
            | SignatureAlgorithm::Bls12381 => DerivationPath::milon_classical(account)?,
        };
        Self::from_derivation_path(mnemonic, passphrase, &path, algorithm)
    }

    /// Derives a signer from a mnemonic and an explicit BIP32 path.
    pub fn from_derivation_path(
        mnemonic: &Mnemonic,
        passphrase: &str,
        path: &DerivationPath,
        algorithm: SignatureAlgorithm,
    ) -> Result<Self> {
        let secret_key = match algorithm {
            SignatureAlgorithm::FnDsa512 => {
                derivation::derive_fn_dsa512(mnemonic, passphrase, path)?
            },
            SignatureAlgorithm::Ed25519
            | SignatureAlgorithm::Secp256k1
            | SignatureAlgorithm::Bls12381 => {
                derivation::derive_classical(mnemonic, passphrase, path)?
            },
        };
        Self::from_secret_key(secret_key, algorithm)
    }
}

impl TryFrom<SecretKey> for LocalSigner {
    type Error = crate::WalletError;

    fn try_from(secret_key: SecretKey) -> Result<Self> {
        let algorithm = match &secret_key {
            SecretKey::Classical(_) => SignatureAlgorithm::Ed25519,
            SecretKey::FnDsa512(_) => SignatureAlgorithm::FnDsa512,
        };
        Self::from_secret_key(secret_key, algorithm)
    }
}

impl fmt::Debug for LocalSigner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LocalSigner")
            .field("algorithm", &self.algorithm)
            .field("public_key", &self.public_key)
            .field("address", &self.address)
            .finish()
    }
}

impl Signer for LocalSigner {
    fn address(&self) -> Address {
        self.address
    }

    fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        self.algorithm
    }

    fn sign_message(&self, message: &[u8]) -> SignerResult<Signature> {
        self.secret_key
            .sign_for(&self.public_key, message)
            .map_err(SignerError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::LocalSigner;
    use crate::{SignatureAlgorithm, Signer, SignerError, WalletError};
    use milon_crypto::secretkey::SecretKey;

    const MESSAGE: &[u8] = b"local signer roundtrip";

    #[test]
    fn random_signers_cover_all_algorithms() {
        for algorithm in SignatureAlgorithm::ALL {
            let signer = LocalSigner::random(algorithm).unwrap();
            let signature = Signer::sign_message(&signer, MESSAGE).unwrap();

            signature
                .verify(MESSAGE, Signer::public_key(&signer))
                .unwrap();
            assert_eq!(Signer::algorithm(&signer), algorithm);
        }
    }

    #[test]
    fn rejects_classical_key_for_fn_dsa() {
        let result =
            LocalSigner::from_secret_key(SecretKey::new_pure(), SignatureAlgorithm::FnDsa512);

        assert!(matches!(
            result,
            Err(WalletError::Signer(SignerError::AlgorithmMismatch))
        ));
    }

    #[test]
    fn rejects_fn_dsa_key_for_classical_algorithms() {
        for algorithm in [
            SignatureAlgorithm::Ed25519,
            SignatureAlgorithm::Secp256k1,
            SignatureAlgorithm::Bls12381,
        ] {
            let result = LocalSigner::from_secret_key(SecretKey::new_fn_dsa512(), algorithm);
            assert!(matches!(
                result,
                Err(WalletError::Signer(SignerError::AlgorithmMismatch))
            ));
        }
    }

    #[test]
    fn rejects_zero_secp_scalar_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            let secret_key = SecretKey::from_bytes(&[0; 32]).unwrap();
            LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Secp256k1)
        });

        assert!(result.is_ok());
        assert!(result.unwrap().is_err());
    }

    #[test]
    fn debug_does_not_expose_secret_key() {
        let secret_key = SecretKey::new();
        let secret_hex = secret_key.to_hex();
        let signer =
            LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Secp256k1).unwrap();

        let debug = format!("{signer:?}");
        assert!(!debug.contains(&secret_hex));
        assert!(debug.contains("Secp256k1"));
    }

    #[test]
    fn signer_interface_is_usable() {
        fn assert_signer<T: Signer>() {}

        assert_signer::<LocalSigner>();

        let signer = LocalSigner::random(SignatureAlgorithm::Ed25519).unwrap();
        let signature = Signer::sign_message(&signer, MESSAGE).unwrap();
        signature
            .verify(MESSAGE, Signer::public_key(&signer))
            .unwrap();
    }
}
