use super::{LocalWallet, PayerAuthorizationPolicy, SigningPolicy};
use crate::{LocalSigner, SignatureAlgorithm, WalletError};
use milon_crypto::secretkey::SecretKey;
use std::sync::Arc;

fn signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).unwrap()
}

#[test]
fn duplicate_signer_does_not_detach_shared_registry() {
    let original = LocalWallet::new(signer(1));
    let mut clone = original.clone();

    let result = clone.register_signer(signer(1));

    assert!(matches!(result, Err(WalletError::DuplicateAccount(_))));
    assert!(Arc::ptr_eq(&original.accounts, &clone.accounts));
}

#[test]
fn signing_policy_maps_transaction_and_instruction_only_semantics() {
    assert!(SigningPolicy::Transaction.requires_threshold());
    assert_eq!(
        SigningPolicy::Transaction.payer_policy(),
        PayerAuthorizationPolicy::Required
    );

    assert!(!SigningPolicy::InstructionOnly.requires_threshold());
    assert_eq!(
        SigningPolicy::InstructionOnly.payer_policy(),
        PayerAuthorizationPolicy::GasRequired
    );
}
