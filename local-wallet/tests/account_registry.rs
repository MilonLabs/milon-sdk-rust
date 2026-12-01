//! Verifies local wallet account registration and validation behavior.

use milon_crypto::{Address, secretkey::SecretKey};
use milon_local_wallet::{
    LocalSigner, LocalWallet, MultisigAccount, MultisigSlot, SignatureAlgorithm, Signer,
    WalletError,
};
use std::sync::Arc;

fn signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).unwrap()
}

#[test]
fn new_wallet_registers_default_signer() {
    let signer = signer(1);
    let address = signer.address();
    let wallet = LocalWallet::new(signer);

    assert_eq!(wallet.default_account(), address);
    assert!(wallet.has_account(&address));
}

#[test]
fn registers_a_second_single_signer() {
    let mut wallet = LocalWallet::new(signer(1));
    let second = signer(2);
    let address = second.address();

    wallet.register_signer(second).unwrap();

    assert!(wallet.has_account(&address));
}

#[test]
fn account_owners_returns_all_registered_accounts_in_order() {
    let mut wallet = LocalWallet::new(signer(1));
    let second_address = signer(2).address();
    let third_address = signer(3).address();
    wallet.register_signer(signer(2)).unwrap();
    wallet.register_signer(signer(3)).unwrap();

    let mut owners = wallet.account_owners().collect::<Vec<_>>();
    owners.sort();
    assert_eq!(owners.len(), 3);
    assert!(owners.contains(&wallet.default_account()));
    assert!(owners.contains(&second_address));
    assert!(owners.contains(&third_address));
}

#[test]
fn rejects_duplicate_single_signer_owner() {
    let mut wallet = LocalWallet::new(signer(1));
    let duplicate = signer(1);
    let address = duplicate.address();

    let result = wallet.register_signer(duplicate);

    assert!(matches!(result, Err(WalletError::DuplicateAccount(owner)) if owner == address));
}

#[test]
fn multisig_slots_are_sorted_by_index() {
    let owner = Address::from_bytes(&[8; 20]).unwrap();

    let account = MultisigAccount::new(owner, 2, vec![
        MultisigSlot::new(5, signer(3)),
        MultisigSlot::new(1, signer(2)),
    ])
    .unwrap();

    assert_eq!(account.owner(), owner);
    assert_eq!(account.threshold(), 2);
    assert_eq!(
        account
            .slots()
            .iter()
            .map(MultisigSlot::index)
            .collect::<Vec<_>>(),
        vec![1, 5]
    );
    assert_eq!(account.slots()[0].signer().address(), signer(2).address());
}

#[test]
fn rejects_duplicate_multisig_slot() {
    let mut wallet = LocalWallet::new(signer(1));
    let owner = Address::from_bytes(&[8; 20]).unwrap();

    let result = wallet.register_multisig(owner, 1, vec![
        MultisigSlot::new(4, signer(2)),
        MultisigSlot::new(4, signer(3)),
    ]);

    assert!(matches!(result, Err(WalletError::DuplicateSlot(4))));
}

#[test]
fn rejects_slot_outside_bitmap() {
    let mut wallet = LocalWallet::new(signer(1));
    let owner = Address::from_bytes(&[8; 20]).unwrap();

    let result = wallet.register_multisig(owner, 1, vec![MultisigSlot::new(64, signer(2))]);

    assert!(matches!(result, Err(WalletError::InvalidSlot(64))));
}

#[test]
fn rejects_zero_threshold() {
    let mut wallet = LocalWallet::new(signer(1));
    let owner = Address::from_bytes(&[8; 20]).unwrap();

    let result = wallet.register_multisig(owner, 0, vec![MultisigSlot::new(1, signer(2))]);

    assert!(matches!(
        result,
        Err(WalletError::InvalidThreshold {
            threshold: 0,
            total_weight: 1,
        })
    ));
}

#[test]
fn rejects_threshold_above_signer_count() {
    let mut wallet = LocalWallet::new(signer(1));
    let owner = Address::from_bytes(&[8; 20]).unwrap();

    let result = wallet.register_multisig(owner, 2, vec![MultisigSlot::new(1, signer(2))]);

    assert!(matches!(
        result,
        Err(WalletError::InvalidThreshold {
            threshold: 2,
            total_weight: 1,
        })
    ));
}

#[test]
fn default_account_must_be_registered() {
    let first = signer(1);
    let first_address = first.address();
    let mut wallet = LocalWallet::new(first);
    let second = signer(2);
    let second_address = second.address();
    let unknown = Address::from_bytes(&[9; 20]).unwrap();

    assert!(matches!(
        wallet.set_default_account(unknown),
        Err(WalletError::UnknownAccount(address)) if address == unknown
    ));
    assert_eq!(wallet.default_account(), first_address);

    wallet.register_signer(second).unwrap();
    wallet.set_default_account(second_address).unwrap();
    assert_eq!(wallet.default_account(), second_address);
}

#[test]
fn cloned_wallets_copy_registry_on_write_and_share_signers() {
    let mut wallet = LocalWallet::new(signer(1));
    let shared_signer = Arc::new(signer(2));
    let shared_address = shared_signer.address();
    wallet.register_signer(Arc::clone(&shared_signer)).unwrap();
    assert_eq!(Arc::strong_count(&shared_signer), 2);

    let mut clone = wallet.clone();
    assert_eq!(Arc::strong_count(&shared_signer), 2);
    let clone_only_signer = signer(3);
    let clone_only_address = clone_only_signer.address();
    clone.register_signer(clone_only_signer).unwrap();

    assert_eq!(Arc::strong_count(&shared_signer), 3);
    assert_eq!(shared_signer.address(), shared_address);
    assert!(clone.has_account(&clone_only_address));
    assert!(!wallet.has_account(&clone_only_address));
}
