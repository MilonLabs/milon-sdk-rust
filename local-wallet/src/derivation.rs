//! Milon HD paths and deterministic classical and FN-DSA key derivation.

use crate::{Mnemonic, Result, SignerError, WalletError};
use core::{fmt, str::FromStr};
use fn_dsa::{
    FN_DSA_LOGN_512, KeyPairGenerator, KeyPairGenerator512, sign_key_size, vrfy_key_size,
};
use hkdf::Hkdf;
use milon_crypto::{fn_dsa::normalize_sign_key512, secretkey::SecretKey};
use near_slip10::{BIP32Path, Curve, derive_key_from_path};
use rand_core::{CryptoRng, RngCore};
use sha2::Sha256;
use zeroize::{Zeroize, Zeroizing};

/// Milon's SLIP-0044 coin type.
pub const MILON_COIN_TYPE: u32 = 1111;
/// The classical signature branch beneath a Milon account path.
pub const MILON_CLASSICAL_SUBPATH: u32 = 0;
/// The post-quantum signature branch beneath a Milon account path.
pub const MILON_PQ_SUBPATH: u32 = 1;

const FN_DSA_HKDF_INFO_PREFIX: &[u8] = b"Milon-fn-dsa512-v1";
const SLIP10_CURVE: Curve = Curve::Ed25519;

/// A validated BIP32 derivation path.
#[derive(Debug, PartialEq, Eq)]
pub struct DerivationPath(BIP32Path);

impl DerivationPath {
    /// Parses a BIP32 path using apostrophe or `H` hardened markers.
    pub fn parse(path: &str) -> Result<Self> {
        BIP32Path::from_str(path)
            .map(Self)
            .map_err(|error| WalletError::InvalidDerivationPath(error.to_string()))
    }

    /// Builds `m/44'/1111'/{account}'/0'` for a classical signer.
    pub fn milon_classical(account: u32) -> Result<Self> {
        Self::milon_with_subpath(account, MILON_CLASSICAL_SUBPATH)
    }

    /// Builds `m/44'/1111'/{account}'/1'` for an FN-DSA signer.
    pub fn milon_pq(account: u32) -> Result<Self> {
        Self::milon_with_subpath(account, MILON_PQ_SUBPATH)
    }

    fn milon_with_subpath(account: u32, subpath: u32) -> Result<Self> {
        Self::parse(&format!("m/44'/{MILON_COIN_TYPE}'/{account}'/{subpath}'"))
    }
}

impl fmt::Display for DerivationPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

pub(crate) fn derive_classical(
    mnemonic: &Mnemonic,
    passphrase: &str,
    path: &DerivationPath,
) -> Result<SecretKey> {
    let seed = mnemonic.to_seed(passphrase);
    let mut derived = derive_key_from_path(seed.as_slice(), SLIP10_CURVE, &path.0)?;
    let secret_bytes = Zeroizing::new(derived.key);
    derived.key.zeroize();
    derived.chain_code.zeroize();
    SecretKey::from_bytes(secret_bytes.as_slice())
        .map_err(SignerError::from)
        .map_err(Into::into)
}

pub(crate) fn derive_fn_dsa512(
    mnemonic: &Mnemonic,
    passphrase: &str,
    path: &DerivationPath,
) -> Result<SecretKey> {
    let seed = mnemonic.to_seed(passphrase);
    let entropy = hkdf_fn_dsa_entropy(&seed, path)?;
    let mut key_generator = KeyPairGenerator512::default();
    let mut sign_key = Zeroizing::new(vec![0_u8; sign_key_size(FN_DSA_LOGN_512)]);
    let mut verify_key = Zeroizing::new(vec![0_u8; vrfy_key_size(FN_DSA_LOGN_512)]);
    let mut rng = SeedRng::new(entropy);
    key_generator.keygen(
        FN_DSA_LOGN_512,
        &mut rng,
        sign_key.as_mut_slice(),
        verify_key.as_mut_slice(),
    );
    let normalized = normalize_sign_key512(sign_key.as_slice()).map_err(SignerError::from)?;
    Ok(SecretKey::FnDsa512(normalized))
}

fn hkdf_fn_dsa_entropy(seed: &[u8; 64], path: &DerivationPath) -> Result<Zeroizing<[u8; 32]>> {
    let mut info = Zeroizing::new(FN_DSA_HKDF_INFO_PREFIX.to_vec());
    info.extend_from_slice(path.to_string().as_bytes());
    let hkdf = Hkdf::<Sha256>::new(Some(&seed[..32]), info.as_slice());
    let mut entropy = Zeroizing::new([0_u8; 32]);
    hkdf.expand(&[], entropy.as_mut()).map_err(|_| {
        WalletError::Signer(SignerError::Crypto(
            milon_crypto::error::Error::InvalidSecretKey,
        ))
    })?;
    Ok(entropy)
}

struct SeedRng {
    entropy: Zeroizing<[u8; 32]>,
    consumed: bool,
}

impl SeedRng {
    fn new(entropy: Zeroizing<[u8; 32]>) -> Self {
        Self {
            entropy,
            consumed: false,
        }
    }
}

impl RngCore for SeedRng {
    fn next_u32(&mut self) -> u32 {
        let mut bytes = [0_u8; 4];
        self.fill_bytes(&mut bytes);
        u32::from_le_bytes(bytes)
    }

    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0_u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    fn fill_bytes(&mut self, destination: &mut [u8]) {
        if self.consumed {
            destination.fill(0);
            return;
        }
        let copied_len = destination.len().min(self.entropy.len());
        destination[..copied_len].copy_from_slice(&self.entropy[..copied_len]);
        destination[copied_len..].fill(0);
        self.consumed = true;
    }

    fn try_fill_bytes(
        &mut self,
        destination: &mut [u8],
    ) -> core::result::Result<(), rand_core::Error> {
        self.fill_bytes(destination);
        Ok(())
    }
}

impl CryptoRng for SeedRng {}

#[cfg(test)]
mod tests {
    use super::SeedRng;
    use rand_core::RngCore;
    use zeroize::Zeroizing;

    #[test]
    fn seed_rng_returns_entropy_once_then_zeroes() {
        let entropy = [0xA5; 32];
        let mut rng = SeedRng::new(Zeroizing::new(entropy));
        let mut first = [0_u8; 32];
        let mut second = [0xFF_u8; 32];

        rng.fill_bytes(&mut first);
        rng.fill_bytes(&mut second);

        assert_eq!(first, entropy);
        assert_eq!(second, [0_u8; 32]);
    }
}
