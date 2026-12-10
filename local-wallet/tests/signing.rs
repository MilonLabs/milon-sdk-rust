//! Verifies authorization-plan validation and atomic local transaction signing.

use milon_crypto::{Address, secretkey::SecretKey};
use milon_local_wallet::{
    AccountAuthorization, AccountSigner, AccountSigners, LocalSigner, LocalWallet, MultisigSlot,
    SignatureAlgorithm, Signer, SigningPlan, WalletError,
};
use milon_primitives::{AccountSignature, Bitmap64, ChainId, Transaction};

fn signer(seed: u8) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).unwrap()
}

fn algorithm_signer(seed: u8, algorithm: SignatureAlgorithm) -> LocalSigner {
    let secret_key = match algorithm {
        SignatureAlgorithm::FnDsa512 => SecretKey::new_fn_dsa512(),
        SignatureAlgorithm::Ed25519
        | SignatureAlgorithm::Secp256k1
        | SignatureAlgorithm::Bls12381 => SecretKey::from_bytes(&[seed; 32]).unwrap(),
    };
    LocalSigner::from_secret_key(secret_key, algorithm).unwrap()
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
        .unwrap();
}

#[test]
fn classical_secret_key_conversion_uses_ed25519_default_account() {
    let secret_key = SecretKey::from_bytes(&[13; 32]).unwrap();
    let expected = Address::from_public_key(&secret_key.ed25519_public());

    let wallet = LocalWallet::try_from(secret_key).unwrap();

    assert_eq!(wallet.default_account(), expected);
}

#[test]
fn fn_dsa_secret_key_conversion_uses_fn_dsa_default_account() {
    let secret_key = SecretKey::new_fn_dsa512();
    let expected = Address::from_public_key(&secret_key.fn_dsa512_public().unwrap());

    let wallet = LocalWallet::try_from(secret_key).unwrap();

    assert_eq!(wallet.default_account(), expected);
}

#[test]
fn invalid_fn_dsa_bytes_are_rejected_before_wallet_conversion() {
    let raw = [0; milon_crypto::fn_dsa::FN_DSA512_SIGN_KEY_LEN];
    assert!(matches!(
        SecretKey::from_bytes(&raw),
        Err(milon_crypto::error::Error::InvalidSecretKey)
    ));
}

#[test]
fn signing_supports_classical_and_fn_dsa_keys() {
    for secret_key in [
        SecretKey::from_bytes(&[14; 32]).unwrap(),
        SecretKey::new_fn_dsa512(),
    ] {
        let wallet = LocalWallet::try_from(secret_key).unwrap();
        let owner = wallet.default_account();
        let plan = SigningPlan::new(owner)
            .authorize(AccountAuthorization::new(owner, vec![0, 1]).with_payer());
        let mut transaction = transaction();

        wallet
            .sign_transaction_with_plan(&mut transaction, &plan)
            .unwrap();
        verify_single_signature(&transaction, owner);
    }
}

#[test]
fn signing_plan_exposes_payer_and_authorizations() {
    let owner = signer(1).address();
    let authorization = AccountAuthorization::new(owner, vec![0, 1]).with_payer();
    let plan = SigningPlan::new(owner).authorize(authorization.clone());

    assert_eq!(plan.payer(), Some(owner));
    assert_eq!(plan.authorizations(), &[authorization]);
}

#[test]
fn signing_plan_exposes_authorization_owners_in_order() {
    let payer = signer(1).address();
    let authorizer = signer(2).address();
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(authorizer, vec![0]))
        .authorize(AccountAuthorization::new(payer, vec![]).with_payer());

    assert_eq!(plan.authorization_owners().collect::<Vec<_>>(), vec![
        authorizer, payer
    ]);
}

#[test]
fn account_snapshot_preserves_chain_signer_metadata() {
    let local_signer = signer(3);
    let public_key = *local_signer.public_key();
    let snapshot = AccountSigners::new(Bitmap64::from_raw(1 << 7), 2, vec![AccountSigner::new(
        public_key, 7, 2,
    )]);

    assert_eq!(snapshot.bitmap(), Bitmap64::from_raw(1 << 7));
    assert_eq!(snapshot.threshold(), 2);
    assert_eq!(snapshot.signers()[0].identity().public_key(), public_key);
    assert_eq!(snapshot.signers()[0].index(), 7);
    assert_eq!(snapshot.signers()[0].weight(), 2);
}

#[test]
fn every_account_signature_binds_to_the_complete_transaction() {
    let alice_signer = signer(1);
    let alice = alice_signer.address();
    let alice_public_key = *alice_signer.public_key();
    let relayer_signer = signer(3);
    let relayer = relayer_signer.address();
    let mut wallet = LocalWallet::new(alice_signer);
    wallet.register_signer(relayer_signer).unwrap();
    let mut transaction = transaction();
    let plan = SigningPlan::new(relayer)
        .authorize(AccountAuthorization::new(alice, vec![0]))
        .authorize(AccountAuthorization::new(relayer, vec![]).with_payer());

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let alice_signature = transaction.signatures()[0].1.clone();
    let ix_hashes = transaction.ix_hashes();
    let tx_hash = transaction.tx_hash();
    let alice_message =
        alice_signature.hash_message(transaction.chain_id(), &alice, &tx_hash, &[(
            0,
            ix_hashes[0],
        )]);
    alice_signature.signatures[0]
        .verify(alice_message.as_bytes(), &alice_public_key)
        .unwrap();

    transaction.stamp += 1;
    let changed_tx_hash = transaction.tx_hash();
    let changed_message =
        alice_signature.hash_message(transaction.chain_id(), &alice, &changed_tx_hash, &[(
            0,
            ix_hashes[0],
        )]);
    assert!(
        alice_signature.signatures[0]
            .verify(changed_message.as_bytes(), &alice_public_key)
            .is_err()
    );
}

#[test]
fn default_account_signs_all_instructions_and_payer_without_a_plan() {
    let local_signer = signer(1);
    let owner = local_signer.address();
    let wallet = LocalWallet::new(local_signer);
    let mut transaction = transaction();

    wallet.sign_transaction(&mut transaction).unwrap();

    let [(signature_owner, account_signature)] = transaction.signatures() else {
        panic!("expected one default-account signature");
    };
    assert_eq!(*signature_owner, owner);
    assert!(account_signature.authorizes_ix(0));
    assert!(account_signature.authorizes_ix(1));
    assert!(account_signature.authorizes_payer());
    assert_eq!(account_signature.signatures.len(), 1);
    verify_single_signature(&transaction, owner);
}

#[test]
fn signs_two_instructions_and_payer_with_one_single_account() {
    let local_signer = signer(1);
    let owner = local_signer.address();
    let public_key = *local_signer.public_key();
    let wallet = LocalWallet::new(local_signer);
    let mut transaction = transaction();
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(owner, vec![0, 1]).with_payer());

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let [(signature_owner, account_signature)] = transaction.signatures() else {
        panic!("expected one account signature");
    };
    assert_eq!(*signature_owner, owner);
    assert!(account_signature.authorizes_ix(0));
    assert!(account_signature.authorizes_ix(1));
    assert!(account_signature.authorizes_payer());
    assert_eq!(account_signature.pubkey, Some(public_key));
    assert_eq!(account_signature.signatures.len(), 1);

    let ix_hashes = transaction.ix_hashes();
    let selected_hashes =
        AccountSignature::collect_ix_hashes(account_signature.auth_bit, &ix_hashes);
    let tx_hash = transaction.tx_hash_with_ix_hashes(&ix_hashes);
    let message =
        account_signature.hash_message(transaction.chain_id(), &owner, &tx_hash, &selected_hashes);
    account_signature.signatures[0]
        .verify(message.as_bytes(), &public_key)
        .unwrap();
}

#[test]
fn rejects_duplicate_authorization_owner_without_mutating_transaction() {
    let owner = signer(1).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(owner, vec![0]).with_payer())
        .authorize(AccountAuthorization::new(owner, vec![1]));

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::DuplicateAuthorization(address)) if address == owner
    ));
    assert_eq!(transaction, before);
}

#[test]
fn rejects_existing_payer_without_payer_authorization_without_mutating_transaction() {
    let owner = signer(1).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    transaction.payer = Some(owner);
    let before = transaction.clone();
    let plan = SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]));

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::MissingPayerAuthorization(address)) if address == owner
    ));
    assert_eq!(transaction, before);
}

#[test]
fn can_append_an_instruction_payer_without_invalidating_existing_signatures() {
    let payer = signer(1).address();
    let other = signer(2);
    let other_owner = other.address();
    let mut wallet = LocalWallet::new(signer(1));
    wallet.register_signer(other).unwrap();
    let mut transaction = transaction();
    let default_plan =
        SigningPlan::new(payer).authorize(AccountAuthorization::new(payer, vec![0]).with_payer());
    wallet
        .sign_transaction_with_plan(&mut transaction, &default_plan)
        .unwrap();
    let hash = transaction.tx_hash();

    let ix_plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(other_owner, vec![1]).with_payer());
    wallet
        .sign_transaction_with_plan(&mut transaction, &ix_plan)
        .unwrap();

    assert_eq!(transaction.tx_hash(), hash);
    assert_eq!(transaction.payer, Some(payer));
    assert_eq!(
        transaction.signatures()[0].1.auth_bit,
        AccountSignature::auth_ix_and_payer(0)
    );
    assert_eq!(
        transaction.signatures()[1].1.auth_bit,
        AccountSignature::auth_ix_and_payer(1)
    );
}

#[test]
fn non_default_payer_requires_an_instruction_bit() {
    let payer = signer(1).address();
    let other_owner = signer(2).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(payer, vec![0, 1]).with_payer())
        .authorize(AccountAuthorization::new(other_owner, Vec::new()).with_payer());

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::InvalidPayerAuthorization(address)) if address == other_owner
    ));
    assert_eq!(transaction, before);
}

#[test]
fn rejects_instruction_index_at_payer_bit_without_mutating_transaction() {
    assert_invalid_instruction_index(63);
}

#[test]
fn rejects_instruction_index_past_transaction_length_without_mutating_transaction() {
    assert_invalid_instruction_index(2);
}

fn assert_invalid_instruction_index(index: u8) {
    let owner = signer(1).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(owner, vec![index]).with_payer());

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::InvalidInstructionIndex(invalid)) if invalid == index
    ));
    assert_eq!(transaction, before);
}

#[test]
fn rejects_unknown_account_without_mutating_transaction() {
    let payer = signer(1).address();
    let unknown = signer(2).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    let before = transaction.clone();
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(payer, vec![0]).with_payer())
        .authorize(AccountAuthorization::new(unknown, vec![1]));

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::UnknownAccount(address)) if address == unknown
    ));
    assert_eq!(transaction, before);
}

#[test]
fn rejects_already_signed_owner_without_mutating_transaction() {
    let owner = signer(1).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    transaction.add_signature(owner, AccountSignature::default());
    let before = transaction.clone();
    let plan =
        SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::TransactionAlreadySigned(address)) if address == owner
    ));
    assert_eq!(transaction, before);
}

#[test]
fn rejects_changing_default_payer_after_signing() {
    let payer = signer(1).address();
    let other_owner = signer(2).address();
    let wallet = LocalWallet::new(signer(1));
    let mut transaction = transaction();
    transaction.add_signature(
        other_owner,
        AccountSignature::unsigned(AccountSignature::auth_ix_and_payer(1)),
    );
    let before = transaction.clone();
    let plan =
        SigningPlan::new(payer).authorize(AccountAuthorization::new(payer, vec![0]).with_payer());

    let result = wallet.sign_transaction_with_plan(&mut transaction, &plan);

    assert!(matches!(
        result,
        Err(WalletError::SignedTransactionPayerChange)
    ));
    assert_eq!(transaction, before);
}

#[test]
fn signs_sorted_threshold_multisig_and_preserves_postcard_order() {
    let multisig_owner = Address::from_bytes(&[8; 20]).unwrap();
    let mut wallet = LocalWallet::new(signer(1));
    let slot_2 = algorithm_signer(2, SignatureAlgorithm::Ed25519);
    let slot_2_public_key = *slot_2.public_key();
    let slot_7 = algorithm_signer(7, SignatureAlgorithm::FnDsa512);
    let slot_7_public_key = *slot_7.public_key();
    let slot_11 = algorithm_signer(11, SignatureAlgorithm::Bls12381);
    wallet
        .register_multisig(multisig_owner, 2, vec![
            MultisigSlot::new(11, slot_11),
            MultisigSlot::new(2, slot_2),
            MultisigSlot::new(7, slot_7),
        ])
        .unwrap();
    let mut transaction = transaction();
    let plan = SigningPlan::new(multisig_owner)
        .authorize(AccountAuthorization::new(multisig_owner, vec![0, 1]).with_payer());

    wallet
        .sign_transaction_with_plan(&mut transaction, &plan)
        .unwrap();

    let [(signature_owner, account_signature)] = transaction.signatures() else {
        panic!("expected one multisig account signature");
    };
    assert_eq!(*signature_owner, multisig_owner);
    assert_eq!(account_signature.sig_bit.raw(), (1 << 2) | (1 << 7));
    assert_eq!(account_signature.signatures.len(), 2);
    assert_eq!(account_signature.pubkey, None);
    assert!(!account_signature.sig_bit.test(11));

    let ix_hashes = transaction.ix_hashes();
    let selected_hashes =
        AccountSignature::collect_ix_hashes(account_signature.auth_bit, &ix_hashes);
    let tx_hash = transaction.tx_hash_with_ix_hashes(&ix_hashes);
    let message = account_signature.hash_message(
        transaction.chain_id(),
        &multisig_owner,
        &tx_hash,
        &selected_hashes,
    );
    account_signature.signatures[0]
        .verify(message.as_bytes(), &slot_2_public_key)
        .unwrap();
    account_signature.signatures[1]
        .verify(message.as_bytes(), &slot_7_public_key)
        .unwrap();

    let encoded = postcard::to_allocvec(&transaction).unwrap();
    let decoded: Transaction = postcard::from_bytes(&encoded).unwrap();
    let [(_, decoded_signature)] = decoded.signatures() else {
        panic!("expected one decoded multisig account signature");
    };
    assert_eq!(decoded_signature.auth_bit, account_signature.auth_bit);
    assert_eq!(decoded_signature.sig_bit, account_signature.sig_bit);
    assert_eq!(decoded_signature.signatures, account_signature.signatures);
    assert_eq!(decoded_signature.pubkey, account_signature.pubkey);
}
