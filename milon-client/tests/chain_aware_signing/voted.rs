use super::{ChainAwareTransport, ed25519_identity, multisig_wallet, wallet};
use milon_client::{WalletFiller, account};
use milon_crypto::secretkey::SecretKey;
use milon_local_wallet::{
    AccountAuthorization, LocalSigner, SignatureAlgorithm, Signer, SigningPlan, WalletError,
};
use milon_primitives::{AUTH_PAYER_BIT, AccountSignature, Bitmap64, ChainId, PackedInstruction};
use milon_provider::{
    ProviderBuilder, ProviderError, SendableTransaction, TerminalTxFiller, TransactionRequest,
};
use milon_rpc_client::RpcClient;
use milon_rpc_types::ApiFailure;
use std::sync::{Arc, atomic::Ordering};

fn fully_filled_voted_request(owner: milon_crypto::Address) -> TransactionRequest {
    let mut request = TransactionRequest::new(vec![
        PackedInstruction::from(vec![1, 2, 3]),
        PackedInstruction::from(vec![4, 5, 6]),
    ])
    .unwrap()
    .with_chain_id(ChainId::new(900_000_001))
    .with_stamp(456)
    .with_payer(owner);
    request.set_voted();
    request
}

fn voted_request_with_relayer(
    owner: milon_crypto::Address,
    payer: milon_crypto::Address,
) -> TransactionRequest {
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(owner, vec![0, 1]))
        .authorize(AccountAuthorization::new(payer, Vec::new()).with_payer());
    TransactionRequest::new(vec![
        PackedInstruction::from(vec![1, 2, 3]),
        PackedInstruction::from(vec![4, 5, 6]),
    ])
    .unwrap()
    .with_chain_id(ChainId::new(900_000_001))
    .with_stamp(456)
    .with_payer(payer)
    .with_signing_plan(plan)
}

#[tokio::test]
async fn voted_transaction_with_relayer_signs_payer_and_keeps_vote_unsigned() {
    let (mut wallet, multisig_owner) = multisig_wallet();
    let relayer = LocalSigner::from_secret_key(
        SecretKey::from_bytes(&[10; 32]).unwrap(),
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();
    let payer = relayer.address();
    wallet.register_signer(relayer).unwrap();
    wallet.set_default_account(payer).unwrap();
    let filler = WalletFiller::new(wallet);
    let client = RpcClient::builder().transport(
        ChainAwareTransport::default().with_signer_results(vec![Err(ApiFailure {
            code: Some(256),
            message: "account not found".into(),
            data: None,
        })]),
        false,
    );
    let provider = ProviderBuilder::new().connect_client(client);

    let mut request = voted_request_with_relayer(multisig_owner, payer);
    request.set_voted();
    let result = filler.fill(&provider, request).await.unwrap();
    let SendableTransaction::Transaction(transaction) = result else {
        panic!("voted transaction must be terminally filled");
    };

    assert_eq!(transaction.signatures().len(), 2);
    let vote_signature = transaction
        .signatures()
        .iter()
        .find(|(owner, _)| *owner == multisig_owner)
        .map(|(_, signature)| signature)
        .unwrap();
    assert_eq!(
        vote_signature.auth_bit,
        AccountSignature::auth_vote_ixes([0, 1])
    );
    assert!(vote_signature.signatures.is_empty());
    let payer_signature = transaction
        .signatures()
        .iter()
        .find(|(owner, _)| *owner == payer)
        .map(|(_, signature)| signature)
        .unwrap();
    assert_eq!(payer_signature.auth_bit, AccountSignature::auth_payer());
    assert!(!payer_signature.signatures.is_empty());
}

#[tokio::test]
async fn voted_transaction_can_infer_sole_multisig_owner_for_single_signer_payer() {
    let (mut wallet, multisig_owner) = multisig_wallet();
    let relayer = LocalSigner::from_secret_key(
        SecretKey::from_bytes(&[11; 32]).unwrap(),
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();
    let payer = relayer.address();
    wallet.register_signer(relayer).unwrap();
    wallet.set_default_account(payer).unwrap();
    let filler = WalletFiller::new(wallet);
    let client = RpcClient::builder().transport(
        ChainAwareTransport::default().with_signer_results(vec![Err(ApiFailure {
            code: Some(256),
            message: "account not found".into(),
            data: None,
        })]),
        false,
    );
    let provider = ProviderBuilder::new().connect_client(client);
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(payer, Vec::new()).with_payer());
    let mut request = TransactionRequest::new(vec![
        PackedInstruction::from(vec![1, 2, 3]),
        PackedInstruction::from(vec![4, 5, 6]),
    ])
    .unwrap()
    .with_chain_id(ChainId::new(900_000_001))
    .with_stamp(456)
    .with_payer(payer)
    .with_signing_plan(plan);
    request.set_voted();

    let result = filler.fill(&provider, request).await.unwrap();
    let SendableTransaction::Transaction(transaction) = result else {
        panic!("voted transaction must be terminally filled");
    };

    assert!(
        transaction
            .signatures()
            .iter()
            .any(|(owner, signature)| *owner == multisig_owner
                && signature.auth_bit == AccountSignature::auth_vote_ixes([0, 1]))
    );
    assert!(
        transaction
            .signatures()
            .iter()
            .any(|(owner, signature)| *owner == payer && signature.authorizes_payer())
    );
}

#[tokio::test]
async fn voted_transaction_with_multisig_payer_signs_current_member_slots() {
    let (wallet, multisig_owner) = multisig_wallet();
    let filler = WalletFiller::new(wallet);
    let transport = ChainAwareTransport::default().with_signer_results(vec![Ok((
        account::Account {
            bitmap: Bitmap64::from_raw((1 << 4) | (1 << 9)),
            weight: 2,
            threshold: 2,
            last_modified_block: 0,
        },
        vec![(ed25519_identity(7), 4, 1), (ed25519_identity(8), 9, 1)],
    ))]);
    let view_calls = Arc::clone(&transport.view_calls);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);

    let result = filler
        .fill(&provider, fully_filled_voted_request(multisig_owner))
        .await
        .unwrap();
    let SendableTransaction::Transaction(transaction) = result else {
        panic!("voted transaction must be terminally filled");
    };

    assert_eq!(transaction.signatures().len(), 1);
    let (owner, signature) = &transaction.signatures()[0];
    assert_eq!(*owner, multisig_owner);
    assert_eq!(
        signature.auth_bit,
        AccountSignature::auth_vote_ixes([0, 1]).set(AUTH_PAYER_BIT)
    );
    assert_eq!(signature.sig_bit, Bitmap64::from_raw((1 << 4) | (1 << 9)));
    assert_eq!(signature.signatures.len(), 2);
    assert!(signature.pubkey.is_none());
    assert_eq!(view_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn voted_transaction_with_single_signer_wallet_requires_multisig_account() {
    let wallet = wallet(7);
    let owner = wallet.default_account();
    let filler = WalletFiller::new(wallet);
    let client = RpcClient::builder().transport(ChainAwareTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);

    let error = filler
        .fill(&provider, fully_filled_voted_request(owner))
        .await
        .unwrap_err();

    let ProviderError::Filler { name, source } = error else {
        panic!("single-signer voted transaction must fail in WalletFiller");
    };
    assert_eq!(name, "WalletFiller");
    assert!(matches!(
        source.downcast_ref::<WalletError>(),
        Some(WalletError::VotedTransactionRequiresMultisig(error_owner)) if *error_owner == owner
    ));
}
