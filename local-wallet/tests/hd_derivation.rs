//! BIP39 mnemonic and HD-derived local signer integration tests.

use bip39::{Language, Mnemonic as Bip39Mnemonic};
use milon_crypto::secretkey::SecretKey;
use milon_local_wallet::{
    DerivationPath, LocalSigner, LocalWallet, Mnemonic, SignatureAlgorithm, Signer, WalletError,
    WordCount,
};
use near_slip10::{BIP32Path, Curve, derive_key_from_path};
use std::str::FromStr;
use zeroize::Zeroizing;

const PHRASE: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
#[test]
fn bip39_vector_phrase_roundtrips() {
    let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
    let phrase = mnemonic.phrase();

    fn assert_zeroizing_string(_: &Zeroizing<String>) {}
    assert_zeroizing_string(&phrase);
    assert_eq!(phrase.as_str(), PHRASE);
    assert_eq!(phrase.split_whitespace().count(), 12);
}

#[test]
fn mnemonic_generation_supports_all_word_counts_and_defaults_to_24() {
    for (word_count, expected_words) in [
        (WordCount::Words12, 12),
        (WordCount::Words15, 15),
        (WordCount::Words18, 18),
        (WordCount::Words21, 21),
        (WordCount::Words24, 24),
    ] {
        let mnemonic = Mnemonic::generate(word_count).unwrap();
        assert_eq!(mnemonic.phrase().split_whitespace().count(), expected_words);
    }

    assert_eq!(
        Mnemonic::generate_default()
            .unwrap()
            .phrase()
            .split_whitespace()
            .count(),
        24
    );
}

#[test]
fn invalid_mnemonic_and_path_are_typed_errors() {
    assert!(matches!(
        Mnemonic::from_phrase("not a valid mnemonic phrase"),
        Err(WalletError::InvalidMnemonic)
    ));
    assert!(matches!(
        DerivationPath::parse("m/not-a-child"),
        Err(WalletError::InvalidDerivationPath(_))
    ));
}

#[test]
fn default_derivation_paths_use_separate_classical_and_pq_subpaths() {
    assert_eq!(
        DerivationPath::milon_classical(7).unwrap().to_string(),
        "m/44'/1111'/7'/0'"
    );
    assert_eq!(
        DerivationPath::milon_pq(7).unwrap().to_string(),
        "m/44'/1111'/7'/1'"
    );
}

#[test]
fn default_signers_are_deterministic_and_account_scoped() {
    let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
    for algorithm in SignatureAlgorithm::ALL {
        let first = LocalSigner::from_mnemonic(&mnemonic, "wallet-pass", 3, algorithm).unwrap();
        let second = LocalSigner::from_mnemonic(&mnemonic, "wallet-pass", 3, algorithm).unwrap();
        let other_account =
            LocalSigner::from_mnemonic(&mnemonic, "wallet-pass", 4, algorithm).unwrap();

        assert_eq!(Signer::public_key(&first), Signer::public_key(&second));
        assert_ne!(
            Signer::public_key(&first),
            Signer::public_key(&other_account)
        );
    }
}

#[test]
fn local_wallet_can_be_created_directly_from_phrase() {
    let wallet =
        LocalWallet::from_phrase(PHRASE, "wallet-pass", 3, SignatureAlgorithm::Ed25519).unwrap();
    let signer = LocalSigner::from_mnemonic(
        &Mnemonic::from_phrase(PHRASE).unwrap(),
        "wallet-pass",
        3,
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();

    assert_eq!(wallet.default_account(), signer.address());
}

#[test]
fn classical_algorithms_share_the_same_slip10_secret() {
    let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
    let path = DerivationPath::milon_classical(2).unwrap();
    let bip32_path = BIP32Path::from_str(&path.to_string()).unwrap();
    let seed = Bip39Mnemonic::parse_in_normalized(Language::English, PHRASE)
        .unwrap()
        .to_seed("shared");
    let derived = derive_key_from_path(seed.as_slice(), Curve::Ed25519, &bip32_path).unwrap();
    let classical_secret = SecretKey::from_bytes(&derived.key).unwrap();

    for (algorithm, expected_public_key) in [
        (
            SignatureAlgorithm::Ed25519,
            classical_secret.ed25519_public(),
        ),
        (
            SignatureAlgorithm::Secp256k1,
            SecretKey::from_bytes_secp(&derived.key)
                .unwrap()
                .secp256k1_public()
                .unwrap(),
        ),
        (
            SignatureAlgorithm::Bls12381,
            classical_secret.bls12381_public(),
        ),
    ] {
        let signer =
            LocalSigner::from_derivation_path(&mnemonic, "shared", &path, algorithm).unwrap();
        assert_eq!(Signer::public_key(&signer), &expected_public_key);
    }
}

#[test]
fn fn_dsa_derivation_is_deterministic_and_signs() {
    let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
    let signer =
        LocalSigner::from_mnemonic(&mnemonic, "quantum", 9, SignatureAlgorithm::FnDsa512).unwrap();
    let repeated =
        LocalSigner::from_mnemonic(&mnemonic, "quantum", 9, SignatureAlgorithm::FnDsa512).unwrap();
    let message = b"deterministic post-quantum signer";
    let signature = Signer::sign_message(&signer, message).unwrap();

    assert_eq!(Signer::public_key(&signer), Signer::public_key(&repeated));
    signature
        .verify(message, Signer::public_key(&signer))
        .unwrap();
}

#[test]
fn custom_derivation_path_is_deterministic() {
    let mnemonic = Mnemonic::from_phrase(PHRASE).unwrap();
    let path = DerivationPath::parse("m/44'/1111'/42'/8'").unwrap();
    let first =
        LocalSigner::from_derivation_path(&mnemonic, "", &path, SignatureAlgorithm::Ed25519)
            .unwrap();
    let second =
        LocalSigner::from_derivation_path(&mnemonic, "", &path, SignatureAlgorithm::Ed25519)
            .unwrap();

    assert_eq!(Signer::public_key(&first), Signer::public_key(&second));
}
