//! Verifies chain-aware signer resolution and transaction signing.

use milon_crypto::{Address, PublicKey, secretkey::SecretKey};
use milon_local_wallet::{
    AccountAuthorization, AccountSigner, AccountSigners, LocalSigner, LocalWallet, MultisigSlot,
    SignatureAlgorithm, Signer, SigningPlan, WalletError,
};
use milon_primitives::{Bitmap64, ChainId, Transaction};
use std::collections::BTreeMap;

fn signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).unwrap()
}

fn transaction() -> Transaction {
    Transaction::new_with_stamp(ChainId::new(900_000_001), 42, None, vec![
        vec![1].into(),
        vec![2].into(),
    ])
}

fn snapshot(bitmap: u64, threshold: u8, signers: Vec<(PublicKey, u8, u8)>) -> AccountSigners {
    AccountSigners::new(
        Bitmap64::from_raw(bitmap),
        threshold,
        signers
            .into_iter()
            .map(|(public_key, index, weight)| AccountSigner::new(public_key, index, weight))
            .collect(),
    )
}

#[test]
fn prepared_existing_account_uses_chain_index_without_pubkey() {
    let local_signer = signer(4);
    let owner = local_signer.address();
    let public_key = *local_signer.public_key();
    let wallet = LocalWallet::new(local_signer);
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(owner, vec![0, 1]).with_payer());
    let snapshots = BTreeMap::from([(owner, Some(snapshot(1 << 9, 1, vec![(public_key, 9, 1)])))]);
    let plan = wallet.prepare_signing_plan(plan, &snapshots).unwrap();
    let mut transaction = transaction();

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let signature = &transaction.signatures()[0].1;
    assert_eq!(signature.pubkey, None);
    assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 9));
    assert_eq!(signature.signatures.len(), 1);
}

#[test]
fn prepared_missing_single_account_keeps_pubkey_mode() {
    let local_signer = signer(5);
    let owner = local_signer.address();
    let public_key = *local_signer.public_key();
    let wallet = LocalWallet::new(local_signer);
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(owner, None)]);
    let plan = wallet.prepare_signing_plan(plan, &snapshots).unwrap();
    let mut transaction = transaction();

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let signature = &transaction.signatures()[0].1;
    assert_eq!(signature.pubkey, Some(public_key));
    assert!(signature.sig_bit.is_empty());
}

#[test]
fn prepared_multisig_uses_chain_weights_and_indices() {
    let owner = Address::from_bytes(&[8; 20]).unwrap();
    let first = signer(6);
    let first_key = *first.public_key();
    let second = signer(7);
    let second_key = *second.public_key();
    let mut wallet = LocalWallet::new(signer(1));
    wallet
        .register_multisig(owner, 2, vec![
            MultisigSlot::new(2, first),
            MultisigSlot::new(7, second),
        ])
        .unwrap();
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(
        owner,
        Some(snapshot((1 << 4) | (1 << 11), 2, vec![
            (first_key, 11, 1),
            (second_key, 4, 2),
        ])),
    )]);
    let plan = wallet.prepare_signing_plan(plan, &snapshots).unwrap();
    let mut transaction = transaction();

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let signature = &transaction.signatures()[0].1;
    assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 4));
    assert_eq!(signature.signatures.len(), 1);
    assert_eq!(signature.pubkey, None);
}

#[test]
fn instruction_only_multisig_accepts_partial_chain_weight() {
    let owner = Address::from_bytes(&[13; 20]).unwrap();
    let local_signer = signer(13);
    let public_key = *local_signer.public_key();
    let wallet =
        LocalWallet::new_multisig(owner, vec![MultisigSlot::new(1, local_signer)], 1).unwrap();
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(owner, Some(snapshot(1 << 6, 5, vec![(public_key, 6, 1)])))]);
    let plan = wallet
        .prepare_instruction_only_signing_plan(plan, &snapshots)
        .unwrap();
    let mut transaction = transaction();

    wallet
        .sign_instruction_only_with_plan(&mut transaction, &plan)
        .unwrap();

    let signature = &transaction.signatures()[0].1;
    assert_eq!(transaction.payer, None);
    assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 6));
    assert_eq!(signature.signatures.len(), 1);
}

#[test]
fn existing_account_without_matching_local_key_is_rejected() {
    let local_signer = signer(8);
    let owner = local_signer.address();
    let wallet = LocalWallet::new(local_signer);
    let foreign_key = *signer(9).public_key();
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(owner, Some(snapshot(1 << 3, 1, vec![(foreign_key, 3, 1)])))]);

    let result = wallet.prepare_signing_plan(plan, &snapshots);

    assert!(matches!(
        result,
        Err(WalletError::InsufficientSignerWeight {
            owner: failed_owner,
            available: 0,
            threshold: 1,
        }) if failed_owner == owner
    ));
}

#[test]
fn missing_multisig_account_is_rejected() {
    let owner = Address::from_bytes(&[10; 20]).unwrap();
    let mut wallet = LocalWallet::new(signer(1));
    wallet
        .register_multisig(owner, 1, vec![MultisigSlot::new(0, signer(10))])
        .unwrap();
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(owner, None)]);

    let result = wallet.prepare_signing_plan(plan, &snapshots);

    assert!(matches!(
        result,
        Err(WalletError::MissingMultisigAccount(failed_owner)) if failed_owner == owner
    ));
}

#[test]
fn malformed_snapshot_bitmap_is_rejected() {
    let local_signer = signer(11);
    let owner = local_signer.address();
    let public_key = *local_signer.public_key();
    let wallet = LocalWallet::new(local_signer);
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let snapshots = BTreeMap::from([(owner, Some(snapshot(1 << 3, 1, vec![(public_key, 2, 1)])))]);

    let result = wallet.prepare_signing_plan(plan, &snapshots);

    assert!(matches!(
        result,
        Err(WalletError::InvalidAccountSnapshot(failed_owner)) if failed_owner == owner
    ));
}

#[test]
fn preparation_requires_every_authorization_owner() {
    let local_signer = signer(12);
    let owner = local_signer.address();
    let wallet = LocalWallet::new(local_signer);
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());

    let result = wallet.prepare_signing_plan(plan, &BTreeMap::new());

    assert!(matches!(
        result,
        Err(WalletError::MissingAccountResolution(failed_owner)) if failed_owner == owner
    ));
}
