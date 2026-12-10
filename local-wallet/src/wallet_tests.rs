use super::LocalWallet;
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
