//! BIP39 mnemonic generation, parsing, and seed derivation.

use crate::{Result, WalletError};
use bip39::{Language, Mnemonic as Bip39Mnemonic};
use rand::{TryRng, rngs::SysRng};
use zeroize::Zeroizing;

/// Supported BIP39 mnemonic lengths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordCount {
    /// A 12-word mnemonic backed by 128 bits of entropy.
    Words12,
    /// A 15-word mnemonic backed by 160 bits of entropy.
    Words15,
    /// An 18-word mnemonic backed by 192 bits of entropy.
    Words18,
    /// A 21-word mnemonic backed by 224 bits of entropy.
    Words21,
    /// A 24-word mnemonic backed by 256 bits of entropy.
    Words24,
}

impl WordCount {
    /// The default mnemonic length for newly generated Milon wallets.
    pub const DEFAULT: Self = Self::Words24;

    const fn entropy_byte_len(self) -> usize {
        match self {
            Self::Words12 => 16,
            Self::Words15 => 20,
            Self::Words18 => 24,
            Self::Words21 => 28,
            Self::Words24 => 32,
        }
    }
}

/// An English BIP39 mnemonic used to derive local signer keys.
pub struct Mnemonic {
    inner: Bip39Mnemonic,
}

impl Mnemonic {
    /// Generates a new 24-word mnemonic.
    pub fn generate_default() -> Result<Self> {
        Self::generate(WordCount::DEFAULT)
    }

    /// Generates a new mnemonic with the requested word count.
    pub fn generate(word_count: WordCount) -> Result<Self> {
        let mut entropy = Zeroizing::new(vec![0_u8; word_count.entropy_byte_len()]);
        SysRng
            .try_fill_bytes(entropy.as_mut_slice())
            .map_err(|_| WalletError::InvalidMnemonic)?;
        let inner = Bip39Mnemonic::from_entropy_in(Language::English, entropy.as_slice())?;
        Ok(Self { inner })
    }

    /// Parses and validates an English BIP39 phrase.
    pub fn from_phrase(phrase: &str) -> Result<Self> {
        let inner = Bip39Mnemonic::parse_in_normalized(Language::English, phrase)?;
        Ok(Self { inner })
    }

    /// Returns the normalized, space-separated mnemonic phrase.
    pub fn phrase(&self) -> Zeroizing<String> {
        Zeroizing::new(self.inner.to_string())
    }

    /// Derives the 64-byte BIP39 seed and zeroizes it when dropped.
    pub(crate) fn to_seed(&self, passphrase: &str) -> Zeroizing<[u8; 64]> {
        Zeroizing::new(self.inner.to_seed(passphrase))
    }
}

#[cfg(test)]
mod tests {
    use super::Mnemonic;
    use bip39::Mnemonic as Bip39Mnemonic;

    const PHRASE: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";
    const EXPECTED_SEED: &str = "2e8905819b8723fe2c1d161860e5ee1830318dbf49a83bd451cfb8440c28bd6fa\
		457fe1296106559a3c80937a1c1069be3a3a5bd381ee6260e8d9739fce1f607";

    #[test]
    fn bip39_vector_produces_expected_seed() {
        let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
        let expected = milon_crypto::decode_hex(EXPECTED_SEED).unwrap();

        assert_eq!(mnemonic.to_seed("TREZOR").as_slice(), expected.as_slice());
    }

    #[test]
    fn bip39_mnemonic_zeroizes_on_drop() {
        fn assert_zeroize_on_drop<T: zeroize::ZeroizeOnDrop>() {}

        assert_zeroize_on_drop::<Bip39Mnemonic>();
    }
}
