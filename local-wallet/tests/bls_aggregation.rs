//! Verifies streaming BLS12-381 signature aggregation.

use blst::min_pk::AggregatePublicKey;
use milon_crypto::{PublicKey, secretkey::SecretKey, signature::Signature};
use milon_local_wallet::{
    BlsSignatureAggregator, LocalSigner, SignatureAlgorithm, Signer, SignerError,
};

const MESSAGE: &[u8] = b"aggregate local BLS signatures";

fn bls_signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Bls12381).unwrap()
}

#[test]
fn aggregates_bls_signatures_and_verifies_with_aggregate_public_key() {
    let signers = [bls_signer(1), bls_signer(2), bls_signer(3)];
    let signatures = signers
        .iter()
        .map(|signer| signer.sign_message(MESSAGE).unwrap())
        .collect::<Vec<_>>();
    let public_keys = signers
        .iter()
        .map(|signer| signer.public_key().to_bls12381().unwrap())
        .collect::<Vec<_>>();
    let public_key_refs = public_keys.iter().collect::<Vec<_>>();

    let mut aggregator = BlsSignatureAggregator::new();
    for signature in &signatures {
        aggregator.add_signature(signature).unwrap();
    }
    assert_eq!(aggregator.len(), 3);

    let aggregate = aggregator.build().unwrap();
    assert_eq!(aggregate.as_bytes().len(), 96);
    let aggregate_public_key = AggregatePublicKey::aggregate(&public_key_refs, true)
        .unwrap()
        .to_public_key();
    aggregate
        .verify(MESSAGE, &PublicKey::from(&aggregate_public_key))
        .unwrap();
}

#[test]
fn empty_aggregator_cannot_build() {
    let result = BlsSignatureAggregator::new().build();

    assert!(matches!(
        result,
        Err(SignerError::EmptyBlsSignatureAggregation)
    ));
}

#[test]
fn non_bls_signature_is_rejected_without_changing_length() {
    let signer = LocalSigner::from_secret_key(
        SecretKey::from_bytes(&[9; 32]).unwrap(),
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();
    let signature = signer.sign_message(MESSAGE).unwrap();
    let mut aggregator = BlsSignatureAggregator::new();

    let result = aggregator.add_signature(&signature);

    assert!(matches!(result, Err(SignerError::AlgorithmMismatch)));
    assert!(aggregator.is_empty());
}

#[test]
fn reset_allows_reusing_the_aggregator() {
    let signer = bls_signer(10);
    let signature = signer.sign_message(MESSAGE).unwrap();
    let mut aggregator = BlsSignatureAggregator::new();

    aggregator.add_signature(&signature).unwrap();
    aggregator.reset();

    assert!(aggregator.is_empty());
    aggregator.add_signature(&signature).unwrap();
    assert_eq!(aggregator.len(), 1);
}

#[test]
fn invalid_bls_encoding_is_rejected() {
    let invalid = Signature::BLS12381(Default::default());
    let mut aggregator = BlsSignatureAggregator::new();

    let result = aggregator.add_signature(&invalid);

    assert!(matches!(result, Err(SignerError::Crypto(_))));
    assert!(aggregator.is_empty());
}
