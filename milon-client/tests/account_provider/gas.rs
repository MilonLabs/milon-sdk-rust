use super::{AccountTransport, CHAIN_ID, RecordingAccountResolver, local_signer, wallet};
use milon_client::{WalletFiller, account, hongbao, social, token};
use milon_idl_core::Method;
use milon_local_wallet::Signer as _;
use milon_primitives::{AccountAuthorization, AccountSignature, AnySigner, Signer, SigningPlan};
use milon_provider::{ProviderBuilder, TerminalTxFiller, TransactionRequest};
use milon_rpc_client::RpcClient;

#[tokio::test]
async fn instruction_payer_takes_precedence_over_default_payer() {
    let (mut wallet, payer_key) = wallet();
    let payer = wallet.default_account();
    let sender = local_signer([8; 32]);
    let sender_address = sender.address();
    wallet.register_signer(sender).unwrap();
    let filler = WalletFiller::with_resolver(wallet, RecordingAccountResolver::default());
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let transfer = token::Transfer {
        from: Signer::new(sender_address),
        token: milon_client::NATIVE_TOKEN,
        to: payer,
        amount: 1,
    }
    .pack()
    .unwrap();
    let create = account::EnsureAccount {
        owner_pk: payer_key,
    }
    .pack()
    .unwrap();

    let request = |plan| {
        TransactionRequest::new(vec![transfer.clone(), create.clone()])
            .unwrap()
            .with_chain_id(CHAIN_ID)
            .with_stamp(456)
            .with_signing_plan(plan)
    };
    let plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(sender_address, vec![0]).with_payer());
    let filled = filler.fill(&provider, request(plan)).await.unwrap();
    let tx = filled.as_transaction().unwrap();
    assert_eq!(tx.payer, Some(payer));
    let [(ix_owner, ix_auth), (default_owner, default_auth)] = tx.signatures() else {
        panic!("expected an instruction payer and a default payer");
    };
    assert_eq!(*ix_owner, sender_address);
    assert_eq!(ix_auth.auth_bit, AccountSignature::auth_ix_and_payer(0));
    assert_eq!(*default_owner, payer);
    assert_eq!(default_auth.auth_bit, AccountSignature::auth_payer());

    let invitation = social::AddCommunityMember {
        admin: Signer::new(sender_address),
        community_did: payer,
        member: Signer::new(payer),
    }
    .pack()
    .unwrap();
    let duplicate_payers = SigningPlan::without_default_payer()
        .authorize(AccountAuthorization::new(sender_address, vec![0, 1]).with_payer())
        .authorize(AccountAuthorization::new(payer, vec![0]).with_payer());
    let request = TransactionRequest::new(vec![invitation, transfer])
        .unwrap()
        .with_chain_id(CHAIN_ID)
        .with_stamp(456)
        .with_signing_plan(duplicate_payers);
    let error = filler.fill(&provider, request).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("conflicting or unused instruction gas authorization")
    );
}

#[tokio::test]
async fn hongbao_claim_uses_sponsor_unless_payment_is_declared() {
    let (mut wallet, _) = wallet();
    let claimant = wallet.default_account();
    let payer = local_signer([8; 32]);
    let payer_address = payer.address();
    wallet.register_signer(payer).unwrap();
    let filler = WalletFiller::with_resolver(wallet, RecordingAccountResolver::default());
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let request = TransactionRequest::from_method(hongbao::ClaimHongbao {
        claimant: AnySigner::new(claimant),
        hongbao_id: payer_address,
    })
    .unwrap()
    .with_chain_id(CHAIN_ID)
    .with_stamp(456);
    let sponsored = filler.fill(&provider, request.clone()).await.unwrap();
    let tx = sponsored.as_transaction().unwrap();
    assert_eq!(tx.instructions()[0].as_slice()[0], 8);
    assert_eq!(tx.payer, None);
    assert_eq!(tx.signatures()[0].1.auth_bit, AccountSignature::auth_ix(0));

    let filled = filler
        .fill(&provider, request.with_payer(payer_address))
        .await
        .unwrap();
    let tx = filled.as_transaction().unwrap();
    assert_eq!(tx.payer, Some(payer_address));
    assert_eq!(
        tx.signatures()[1].1.auth_bit,
        AccountSignature::auth_payer()
    );
}

#[tokio::test]
async fn vote_batch_rejects_sponsor_fallback_for_another_instruction() {
    let (mut wallet, _) = wallet();
    let owner = wallet.default_account();
    let claimant = local_signer([8; 32]);
    let claimant_address = claimant.address();
    wallet.register_signer(claimant).unwrap();
    let filler = WalletFiller::with_resolver(wallet, RecordingAccountResolver::default());
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let vote = account::Vote {
        owner: AnySigner::new(owner),
        proposal_hash: [4; 32].into(),
    }
    .pack()
    .unwrap();
    let claim = hongbao::ClaimHongbao {
        claimant: AnySigner::new(claimant_address),
        hongbao_id: owner,
    }
    .pack()
    .unwrap();
    let request = |claimant_auth| {
        let plan = SigningPlan::without_default_payer()
            .authorize(AccountAuthorization::new(owner, vec![0]).with_payer())
            .authorize(claimant_auth);
        TransactionRequest::new(vec![vote.clone(), claim.clone()])
            .unwrap()
            .with_chain_id(CHAIN_ID)
            .with_stamp(456)
            .with_signing_plan(plan)
    };
    let claimant_auth = AccountAuthorization::new(claimant_address, vec![1]);
    let error = filler
        .fill(&provider, request(claimant_auth.clone()))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("requires explicit gas payment"));

    let filled = filler
        .fill(&provider, request(claimant_auth.with_payer()))
        .await
        .unwrap();
    let tx = filled.as_transaction().unwrap();
    assert_eq!(tx.payer, None);
    assert_eq!(
        tx.signatures()[0].1.auth_bit,
        AccountSignature::auth_ix_and_payer(0)
    );
    assert_eq!(
        tx.signatures()[1].1.auth_bit,
        AccountSignature::auth_ix_and_payer(1)
    );
}

#[tokio::test]
async fn raw_account_creation_rejects_an_extra_business_signature() {
    let (wallet, payer_key) = wallet();
    let payer = wallet.default_account();
    let filler = WalletFiller::with_resolver(wallet, RecordingAccountResolver::default());
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let create = account::EnsureAccount {
        owner_pk: payer_key,
    }
    .pack()
    .unwrap();
    let request = TransactionRequest::new(vec![create])
        .unwrap()
        .with_chain_id(CHAIN_ID)
        .with_stamp(456);
    let filled = filler.fill(&provider, request.clone()).await.unwrap();
    assert_eq!(
        filled.as_transaction().unwrap().signatures()[0].1.auth_bit,
        AccountSignature::auth_payer()
    );

    let plan =
        SigningPlan::new(payer).authorize(AccountAuthorization::new(payer, vec![0]).with_payer());
    let error = filler
        .fill(&provider, request.with_signing_plan(plan))
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("business signers of instruction 0")
    );
}
