//! Verifies the explicit instruction-only local wallet signing API.

use milon_crypto::{Address, secretkey::SecretKey};
use milon_local_wallet::{
    AccountAuthorization, LocalSigner, LocalWallet, SignatureAlgorithm, Signer, SigningPlan,
    WalletError,
};
use milon_primitives::{AccountSignature, ChainId, Transaction};

fn signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).expect("fixed secret key");
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).expect("local signer")
}

fn transaction() -> Transaction {
    Transaction::new_with_stamp(ChainId::new(900_000_001), 42, None, vec![
        vec![1].into(),
        vec![2].into(),
    ])
}

fn verify_single_signature(transaction: &Transaction, owner: Address) {
    let [(signature_owner, account_signature)] = transaction.signatures() else {
        panic!("expected one account signature");
    };
    let public_key = account_signature
        .pubkey
        .as_ref()
        .expect("single account signature must include its public key");
    let ix_hashes = transaction.ix_hashes();
    let selected_hashes =
        AccountSignature::collect_ix_hashes(account_signature.auth_bit, &ix_hashes);
    let tx_hash = transaction.tx_hash_with_ix_hashes(&ix_hashes);
    let message =
        account_signature.hash_message(transaction.chain_id(), &owner, &tx_hash, &selected_hashes);

    assert_eq!(*signature_owner, owner);
    account_signature.signatures[0]
        .verify(message.as_bytes(), public_key)
        .expect("verify instruction-only signature");
}

#[test]
fn ordinary_signing_rejects_instruction_only_plan_without_mutating_transaction() {
    let local_signer = signer(1);
    let owner = local_signer.address();
    let wallet = LocalWallet::new(local_signer);
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0, 1]));

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::MissingPayerAuthorization(address)) if address == owner
    ));
    assert_eq!(transaction, before);
}

#[test]
fn instruction_only_signing_signs_authorized_instructions_without_setting_a_payer() {
    let local_signer = signer(1);
    let owner = local_signer.address();
    let wallet = LocalWallet::new(local_signer);
    let mut transaction = transaction();
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(owner, vec![0, 1]).with_payer());

    wallet
        .sign_instruction_only_with_plan(&mut transaction, &plan)
        .expect("sign instruction-only plan");

    let [(signature_owner, account_signature)] = transaction.signatures() else {
        panic!("expected one account signature");
    };
    assert_eq!(transaction.payer, None);
    assert_eq!(*signature_owner, owner);
    assert!(account_signature.authorizes_ix(0));
    assert!(account_signature.authorizes_ix(1));
    assert!(account_signature.authorizes_payer());
    verify_single_signature(&transaction, owner);
}

#[test]
fn instruction_only_signing_requires_gas_authorization_without_mutating_transaction() {
    let owner = signer(1).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]));

    let result = wallet.sign_instruction_only_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::MissingPayerAuthorization(address)) if address == owner
    ));
    assert_eq!(transaction, before);
}
