use milon_client::{
    AccountProviderExt, AccountResolver, MethodProvider, MilonProviderBuilderExt, WalletFiller,
    account,
};
use milon_crypto::{Address, PublicKey, secretkey::SecretKey};
use milon_idl_core::Method as IdlMethod;
use milon_local_wallet::{
    AccountAuthorization, AccountSigners, LocalSigner, LocalWallet, SignatureAlgorithm, Signer,
    SigningPlan,
};
use milon_primitives::{
    AccountSignature, AnySigner, B256, Bitmap64, ChainId, Signer as ChainSigner, TxHash,
};
use milon_provider::{ProviderBuilder, ProviderError, TerminalTxFiller, TransactionRequest};
use milon_rpc_client::RpcClient;
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{Arc, Mutex, atomic::Ordering},
};
#[path = "account_provider/transport.rs"]
mod transport;
use transport::{AccountTransport, CHAIN_ID, PROPOSAL_TX_HASH, proposal};

#[derive(Clone, Debug, Default)]
struct RecordingAccountResolver {
    requested_owners: Arc<Mutex<Vec<Vec<Address>>>>,
}

impl AccountResolver for RecordingAccountResolver {
    fn resolve<'a, P>(
        &'a self,
        _provider: &'a P,
        owners: &'a [Address],
    ) -> impl Future<Output = Result<BTreeMap<Address, Option<AccountSigners>>, ProviderError>> + Send + 'a
    where
        P: MethodProvider,
    {
        let owners = owners.to_vec();
        let requested_owners = Arc::clone(&self.requested_owners);
        async move {
            requested_owners
                .lock()
                .expect("requested owner lock")
                .push(owners.clone());
            Ok(owners.into_iter().map(|owner| (owner, None)).collect())
        }
    }
}

fn wallet() -> (LocalWallet, PublicKey) {
    let secret_key = SecretKey::from_bytes(&[7; 32]).expect("fixed signer");
    let signer =
        LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).expect("signer");
    let public_key = *signer.public_key();
    (LocalWallet::new(signer), public_key)
}

fn local_signer(seed: [u8; 32]) -> LocalSigner {
    let secret_key = SecretKey::from_bytes(&seed).expect("fixed signer");
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).expect("signer")
}

fn public_key(seed: [u8; 32]) -> PublicKey {
    let secret_key = SecretKey::from_bytes(&seed).expect("fixed signer");
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519)
        .expect("signer")
        .public_key()
        .to_owned()
}

#[tokio::test]
async fn create_account_submits_signed_account_create_transaction() {
    let transport = AccountTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let chain_head_calls = Arc::clone(&transport.chain_head_calls);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, public_key) = wallet();
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    let tx_hash = provider.create_account().await.expect("submit create");

    assert_eq!(tx_hash, TxHash::new([9; 32]));
    assert_eq!(chain_head_calls.load(Ordering::SeqCst), 1);
    let submitted = submitted.lock().expect("submitted transaction lock");
    assert_eq!(submitted.len(), 1);
    let transaction = &submitted[0];
    assert_eq!(transaction.payer, Some(wallet.default_account()));
    assert_eq!(transaction.signatures().len(), 1);

    let expected = account::Create {
        owner_pk: public_key,
    }
    .pack()
    .expect("pack expected create");
    assert_eq!(transaction.instructions(), &[expected]);
}

#[tokio::test]
async fn wallet_enabled_account_methods_sign_instruction_with_every_registered_signer() {
    let transport = AccountTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (mut wallet, public_key) = wallet();
    let signer_b = local_signer([8; 32]);
    let signer_c = local_signer([9; 32]);
    let signer_b_address = signer_b.address();
    let signer_c_address = signer_c.address();
    wallet.register_signer(signer_b).expect("register signer b");
    wallet.register_signer(signer_c).expect("register signer c");
    let signer_a_address = wallet.default_account();
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);

    provider.create_account().await.expect("submit create");

    let submitted = submitted.lock().expect("submitted transaction lock");
    let transaction = &submitted[0];
    assert_eq!(transaction.signatures().len(), 3);
    assert_eq!(transaction.payer, Some(signer_a_address));
    for (address, signature) in transaction.signatures() {
        assert!(signature.authorizes_ix(0));
        assert_eq!(*address == signer_a_address, signature.authorizes_payer());
    }
    let signature_addresses = transaction
        .signatures()
        .iter()
        .map(|(address, _)| *address)
        .collect::<Vec<_>>();
    assert!(signature_addresses.contains(&signer_a_address));
    assert!(signature_addresses.contains(&signer_b_address));
    assert!(signature_addresses.contains(&signer_c_address));
    assert_eq!(
        transaction.instructions()[0],
        account::Create {
            owner_pk: public_key
        }
        .pack()
        .expect("pack create")
    );
}

// #[tokio::test]
// async fn wallet_provider_create_account_uses_bound_wallet() {
//     let transport = AccountTransport::default();
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//     let provider = ProviderBuilder::new().connect_client(client);
//     let (wallet, public_key) = wallet();
//     let wallet_account = wallet.default_account();
//     let provider_handle = Arc::new(provider);
//     let signed_provider = WalletProvider::new(provider_handle, wallet);
//
//     let tx_hash = signed_provider
//         .create_account()
//         .await
//         .expect("submit create");
//
//     assert_eq!(tx_hash, TxHash::new([9; 32]));
//     let submitted = submitted.lock().expect("submitted transaction lock");
//     assert_eq!(submitted.len(), 1);
//     let transaction = &submitted[0];
//     assert_eq!(transaction.payer, Some(wallet_account));
//     assert_eq!(transaction.signatures().len(), 1);
//
//     let expected = account::Create {
//         owner_pk: public_key,
//     }
//     .pack()
//     .expect("pack expected create");
//     assert_eq!(transaction.instructions(), &[expected]);
// }
//
// #[tokio::test]
// async fn wallet_provider_accepts_arc_provider_as_owned_provider() {
//     let client = RpcClient::builder().transport(AccountTransport::default(), false);
//     let provider = Arc::new(ProviderBuilder::new().connect_client(client));
//     let (wallet, _) = wallet();
//     let signed_provider = WalletProvider::from_provider(provider, wallet);
//
//     let account = signed_provider.account().await.expect("account");
//
//     assert_eq!(account.threshold, 1);
// }

#[tokio::test]
async fn get_vote_proposal_selects_the_hash_from_a_shared_first_vote_transaction() {
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let owner = Address::default();
    let expected = proposal(3);
    let proposal_hash = expected.proposal_hash(CHAIN_ID);

    let (meta, ..) = provider.get_vote(owner, proposal_hash).await.expect("vote");
    assert_eq!(meta.proposal_hash, proposal_hash);
    assert_eq!(meta.proposal_tx_hash, PROPOSAL_TX_HASH);
    let decoded = provider
        .get_vote_proposal(owner, proposal_hash)
        .await
        .expect("vote proposal");
    assert_eq!(decoded.instructions, expected.instructions);
    assert_eq!(decoded.auth_bit, expected.auth_bit);
}

#[tokio::test]
async fn get_vote_proposal_rejects_a_hash_registered_for_another_owner() {
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let proposal_hash = proposal(4).proposal_hash(CHAIN_ID);

    let error = provider
        .get_vote_proposal(Address::default(), proposal_hash)
        .await
        .expect_err("proposal belongs to another owner");

    assert!(matches!(
        error,
        milon_client::AppProviderError::VoteProposalNotFound { tx_hash }
            if tx_hash == PROPOSAL_TX_HASH
    ));
}

#[tokio::test]
async fn create_account_reuses_cached_chain_id() {
    let transport = AccountTransport::default();
    let chain_head_calls = Arc::clone(&transport.chain_head_calls);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, _) = wallet();
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    provider.create_account().await.expect("first submit");
    provider.create_account().await.expect("second submit");

    assert_eq!(chain_head_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn multisig_and_vote_writes_submit_generated_account_instructions() {
    let transport = AccountTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, public_key) = wallet();
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);
    let owner = ChainSigner::new(wallet.default_account());
    provider
        .create_multisig(vec![public_key], vec![1], 1)
        .await
        .expect("submit create multisig");
    provider
        .vote_init(proposal(3))
        .await
        .expect("submit vote init");

    let submitted = submitted.lock().expect("submitted transaction lock");
    assert_eq!(submitted.len(), 2);
    assert_eq!(submitted[0].instructions(), &[account::CreateMultisig {
        owner,
        signers: vec![public_key],
        weights: vec![1],
        threshold: 1,
    }
    .pack()
    .expect("pack create multisig")]);
    let expected = account::VoteInit {
        owner: AnySigner::new(*owner.address()),
        proposal: proposal(3),
    }
    .pack()
    .expect("pack expected vote init");
    assert_eq!(submitted[1].instructions(), &[expected]);
}

#[tokio::test]
async fn any_signer_method_uses_owner_as_gas_signer_without_transaction_payer() {
    let transport = AccountTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, _) = wallet();
    let owner = wallet.default_account();
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);

    provider
        .vote(B256::new([4; 32]))
        .await
        .expect("submit AnySigner method");

    let submitted = submitted.lock().expect("submitted transaction lock");
    let transaction = &submitted[0];
    let [(signature_owner, signature)] = transaction.signatures() else {
        panic!("AnySigner method must produce one owner signature");
    };
    assert_eq!(transaction.payer, None);
    assert_eq!(*signature_owner, owner);
    assert_eq!(signature.auth_bit, AccountSignature::auth_ix_and_payer(0));
    assert!(signature.authorizes_payer());
}

#[tokio::test]
async fn any_signer_method_rejects_an_explicit_payer() {
    let (wallet, _) = wallet();
    let owner = wallet.default_account();
    let filler = WalletFiller::new(wallet);
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let request = TransactionRequest::from_method(account::Vote {
        owner: AnySigner::new(owner),
        proposal_hash: B256::new([4; 32]),
    })
    .expect("create AnySigner request")
    .with_chain_id(ChainId::new(900_000_001))
    .with_stamp(456)
    .with_payer(owner);

    let error = filler
        .fill(&provider, request)
        .await
        .expect_err("instruction-only request with payer must fail");

    assert!(matches!(
        error,
        ProviderError::InvalidTransactionRequest { reason }
            if reason == "instruction-only request must not set payer"
    ));
}

#[tokio::test]
async fn instruction_only_explicit_plan_retains_all_authorizations() {
    let (mut wallet, _) = wallet();
    let owner = wallet.default_account();
    let secondary_secret_key = SecretKey::from_bytes(&[8; 32]).expect("fixed signer");
    let secondary_signer =
        LocalSigner::from_secret_key(secondary_secret_key, SignatureAlgorithm::Ed25519)
            .expect("secondary signer");
    let secondary_owner = secondary_signer.address();
    wallet
        .register_signer(secondary_signer)
        .expect("register signer");

    let resolver = RecordingAccountResolver::default();
    let requested_owners = Arc::clone(&resolver.requested_owners);
    let filler = WalletFiller::with_resolver(wallet, resolver);
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let plan = SigningPlan::new(owner)
        .authorize(AccountAuthorization::new(secondary_owner, vec![0]))
        .authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
    let request = TransactionRequest::from_method(account::Vote {
        owner: AnySigner::new(owner),
        proposal_hash: B256::new([4; 32]),
    })
    .expect("create AnySigner request")
    .with_chain_id(ChainId::new(900_000_001))
    .with_stamp(456)
    .with_signing_plan(plan);

    let sendable = filler
        .fill(&provider, request)
        .await
        .expect("fill instruction-only request");
    let transaction = sendable.as_transaction().expect("filled transaction");

    assert_eq!(transaction.payer, None);
    assert_eq!(
        transaction
            .signatures()
            .iter()
            .map(|(signature_owner, _)| *signature_owner)
            .collect::<Vec<_>>(),
        vec![secondary_owner, owner]
    );
    assert_eq!(
        transaction.signatures()[0].1.auth_bit,
        AccountSignature::auth_ixes([0])
    );
    assert_eq!(
        transaction.signatures()[1].1.auth_bit,
        AccountSignature::auth_ix_and_payer(0)
    );
    assert_eq!(
        *requested_owners.lock().expect("requested owner lock"),
        vec![vec![secondary_owner, owner]]
    );
}

#[tokio::test]
async fn signer_method_retains_payer_authorization() {
    let transport = AccountTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, _) = wallet();
    let owner = wallet.default_account();
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);

    provider
        .create_multisig(vec![public_key([8; 32])], vec![1], 1)
        .await
        .expect("submit Signer method");

    let submitted = submitted.lock().expect("submitted transaction lock");
    let transaction = &submitted[0];
    let [(signature_owner, signature)] = transaction.signatures() else {
        panic!("Signer method must produce one owner signature");
    };
    assert_eq!(transaction.payer, Some(owner));
    assert_eq!(*signature_owner, owner);
    assert!(signature.authorizes_payer());
}

#[tokio::test]
async fn account_view_methods_decode_typed_outputs() {
    let client = RpcClient::builder().transport(AccountTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let (wallet, _) = wallet();
    let owner = wallet.default_account();

    let account = provider.account(owner).await.expect("account");
    let signers = provider.list_signers(owner).await.expect("signers");
    let resolved = provider
        .resolve_signers(owner, Bitmap64::from_raw(1 << 3), account::ResolvePolicy {
            min_signers: Some(1),
        })
        .await
        .expect("resolved");
    let vote = provider
        .get_vote(owner, B256::new([4; 32]))
        .await
        .expect("vote");
    let active_votes = provider
        .list_active_votes(owner)
        .await
        .expect("active votes");

    assert_eq!(account.threshold, 1);
    assert_eq!(signers.0.threshold, 2);
    let identity = account::SignerIdentity::Keyless {
        address_seed: [7; 32].into(),
    };
    assert_eq!(signers.1.len(), 2);
    assert_eq!(signers.1[1], (identity.clone(), 3, 1));
    assert_eq!(resolved, vec![identity]);
    assert!(vote.2);
    assert_eq!(active_votes.len(), 1);
    assert!(!active_votes[0].2);
}
