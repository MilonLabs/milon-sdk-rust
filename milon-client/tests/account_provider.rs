use bytes::Bytes;
use futures_util::future::Ready;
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
    AccountSignature, AnySigner, B256, Bitmap64, ChainHead, ChainId, PackedInstruction,
    Signer as ChainSigner, SignerIdentity, Transaction, TxHash,
};
use milon_provider::{ProviderBuilder, ProviderError, TerminalTxFiller, TransactionRequest};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::Service;

#[derive(Clone, Default)]
struct AccountTransport {
    chain_head_calls: Arc<AtomicUsize>,
    submitted: Arc<Mutex<Vec<Transaction>>>,
}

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

impl Service<RequestPacket> for AccountTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let bytes = match request.method {
            Method::ChainHead => {
                self.chain_head_calls.fetch_add(1, Ordering::SeqCst);
                let chain_head = ChainHead {
                    chain_id: ChainId::new(900_000_001),
                    block_height: 8,
                    block_hash: TxHash::new([7; 32]),
                    timestamp_msecs: 456,
                    genesis_hash: [9; 32].into(),
                };
                postcard::to_allocvec(&chain_head).expect("encode chain head")
            },
            Method::SubmitTx => {
                let transaction: Transaction =
                    postcard::from_bytes(&request.body).expect("decode transaction");
                self.submitted
                    .lock()
                    .expect("submitted transaction lock")
                    .push(transaction);
                [9_u8; 32].to_vec()
            },
            Method::GetTxByHash => transaction_history_response(),
            Method::View => {
                let instruction = postcard::from_bytes(&request.body).expect("decode view");
                view_payload(&instruction)
            },
            Method::BatchView => view_response(&request.body),
            other => panic!("unexpected method: {other:?}"),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(bytes),
            None,
        )))
    }
}

fn view_payload(instruction: &PackedInstruction) -> Vec<u8> {
    match discriminator(instruction) {
        11094 => postcard::to_allocvec(&account::Account {
            bitmap: Bitmap64::from_raw(3),
            weight: 2,
            threshold: 1,
            last_modified_block: 0,
        })
        .expect("encode account"),
        24766 => postcard::to_allocvec(&(
            account::Account {
                bitmap: Bitmap64::from_raw((1 << 0) | (1 << 3)),
                weight: 3,
                threshold: 2,
                last_modified_block: 0,
            },
            vec![
                (SignerIdentity::from(public_key([7; 32])), 0_u8, 2_u8),
                (
                    SignerIdentity::Keyless {
                        address_seed: [7; 32],
                    },
                    3,
                    1,
                ),
            ],
        ))
        .expect("encode signer list"),
        27426 => postcard::to_allocvec(&vec![SignerIdentity::Keyless {
            address_seed: [7; 32],
        }])
        .expect("encode resolved"),
        52139 => postcard::to_allocvec(&(vote_meta([4; 32]), Bitmap64::from_raw(1), true))
            .expect("encode vote"),
        46107 => postcard::to_allocvec(&vec![(vote_meta([5; 32]), Bitmap64::from_raw(2), false)])
            .expect("encode active votes"),
        other => panic!("unexpected view discriminator: {other}"),
    }
}

fn view_response(body: &[u8]) -> Vec<u8> {
    let instructions: Vec<PackedInstruction> = postcard::from_bytes(body).expect("decode view");
    let results: Vec<Result<Vec<u8>, ApiFailure>> = if instructions.len() > 1 {
        (0..instructions.len())
            .map(|_| {
                Err(ApiFailure {
                    code: Some(256),
                    message: "account not found".to_owned(),
                    data: None,
                })
            })
            .collect()
    } else {
        vec![Ok(view_payload(&instructions[0]))]
    };
    postcard::to_allocvec(&results).expect("encode view response")
}

fn discriminator(instruction: &PackedInstruction) -> u16 {
    let wire = instruction.as_slice();
    u16::from_le_bytes([wire[1], wire[2]])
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

fn transaction_history_response() -> Vec<u8> {
    let owner = Address::default();
    let proposal = account::VoteProposal {
        instructions: vec![vec![1, 2, 3]],
        auth_bit: Bitmap64::from_raw(1),
    };
    let instruction = account::VoteInit {
        owner: AnySigner::new(owner),
        intent_hash: B256::new([4; 32]),
        proposal: proposal.clone(),
    }
    .pack()
    .expect("pack vote init");

    let mut response = Vec::new();
    for value in [
        postcard::to_allocvec(&0_u8).expect("encode history type"),
        postcard::to_allocvec(&0_u64).expect("encode stamp"),
        postcard::to_allocvec(&Option::<u8>::None).expect("encode payer"),
        postcard::to_allocvec(&Vec::<milon_primitives::TxSignature>::new())
            .expect("encode signatures"),
        postcard::to_allocvec(&vec![instruction]).expect("encode instructions"),
        postcard::to_allocvec(&[0_u8; 12]).expect("encode tx id"),
        postcard::to_allocvec(&B256::new([6; 32])).expect("encode tx hash"),
        postcard::to_allocvec(&0_u8).expect("encode state"),
        postcard::to_allocvec(&Vec::<()>::new()).expect("encode access"),
        postcard::to_allocvec(&Vec::<()>::new()).expect("encode events"),
        postcard::to_allocvec(&Option::<u16>::None).expect("encode error"),
        postcard::to_allocvec(&0_u64).expect("encode gas"),
    ] {
        response.extend(value);
    }
    response
}

fn vote_meta(intent_hash: [u8; 32]) -> account::VoteMeta {
    account::VoteMeta {
        intent_hash: B256::new(intent_hash),
        expires_at_ms: 1_700_000_000,
        source_tx_hash: B256::new([6; 32]),
    }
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
async fn get_vote_proposal_decodes_vote_init_from_source_transaction() {
    let transport = AccountTransport::default();
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);

    let proposal = provider
        .get_vote_proposal(Address::default(), B256::new([4; 32]))
        .await
        .expect("vote proposal");

    assert_eq!(proposal.instructions, vec![vec![1, 2, 3]]);
    assert_eq!(proposal.auth_bit, Bitmap64::from_raw(1));
}

#[tokio::test]
async fn get_vote_proposal_rejects_source_transaction_without_matching_intent() {
    let transport = AccountTransport::default();
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);

    let error = provider
        .get_vote_proposal(Address::default(), B256::new([5; 32]))
        .await
        .expect_err("missing vote proposal should fail");

    assert!(matches!(
        error,
        milon_client::AppProviderError::VoteProposalNotFound { .. }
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
        .vote_init(B256::new([4; 32]), account::VoteProposal {
            instructions: vec![vec![1, 2, 3]],
            auth_bit: Bitmap64::from_raw(1),
        })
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
    assert_eq!(discriminator(&submitted[1].instructions()[0]), 52917);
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
        intent_hash: B256::new([4; 32]),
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
        intent_hash: B256::new([4; 32]),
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
