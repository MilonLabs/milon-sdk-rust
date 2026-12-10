//! Verifies batch chain signer lookup and prepared client submission.

use bytes::Bytes;
use futures_util::future::Ready;
use milon_client::{AccountProviderExt, AccountSignerList, MilonProviderBuilderExt, account};
use milon_crypto::{PublicKey, secretkey::SecretKey};
use milon_local_wallet::{
    LocalSigner, LocalWallet, MultisigSlot, SignatureAlgorithm, Signer, WalletError,
};
use milon_primitives::{Bitmap64, ChainHead, ChainId, PackedInstruction, Transaction, TxHash};
use milon_provider::{ProviderBuilder, ProviderError};
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::Service;

type SignerResults = Vec<Result<AccountSignerList, ApiFailure>>;

#[derive(Clone, Default)]
struct ChainAwareTransport {
    chain_head_calls: Arc<AtomicUsize>,
    view_calls: Arc<AtomicUsize>,
    viewed_instruction_counts: Arc<Mutex<Vec<usize>>>,
    signer_results: Arc<Mutex<Option<SignerResults>>>,
    submitted: Arc<Mutex<Vec<Transaction>>>,
}

impl ChainAwareTransport {
    fn with_signer_results(self, results: SignerResults) -> Self {
        *self.signer_results.lock().unwrap() = Some(results);
        self
    }
}

impl Service<RequestPacket> for ChainAwareTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let body = match request.method {
            Method::ChainHead => {
                self.chain_head_calls.fetch_add(1, Ordering::SeqCst);
                postcard::to_allocvec(&ChainHead {
                    chain_id: ChainId::new(900_000_001),
                    block_height: 8,
                    block_hash: TxHash::new([7; 32]),
                    timestamp_msecs: 456,
                    genesis_hash: [9; 32].into(),
                })
                .unwrap()
            },
            Method::BatchView => self.view_response(&request.body),
            Method::SubmitTx => {
                let transaction: Transaction = postcard::from_bytes(&request.body).unwrap();
                self.submitted.lock().unwrap().push(transaction);
                [9_u8; 32].to_vec()
            },
            other => panic!("unexpected method: {other:?}"),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(body),
            None,
        )))
    }
}

impl ChainAwareTransport {
    fn view_response(&self, body: &[u8]) -> Vec<u8> {
        let instructions: Vec<PackedInstruction> = postcard::from_bytes(body).unwrap();
        self.view_calls.fetch_add(1, Ordering::SeqCst);
        self.viewed_instruction_counts
            .lock()
            .unwrap()
            .push(instructions.len());
        let results = self
            .signer_results
            .lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| {
                instructions
                    .iter()
                    .map(|_| Ok(default_signer_list()))
                    .collect()
            });
        let encoded = results
            .into_iter()
            .map(|result| result.map(|value| postcard::to_allocvec(&value).unwrap()))
            .collect::<Vec<_>>();
        postcard::to_allocvec(&encoded).unwrap()
    }
}

fn default_signer_list() -> AccountSignerList {
    (
        account::Account {
            bitmap: Bitmap64::from_raw(1),
            weight: 1,
            threshold: 1,
            last_modified_block: 0,
        },
        vec![(ed25519_identity(7), 0, 1)],
    )
}

fn public_key(seed: u8) -> PublicKey {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519)
        .unwrap()
        .public_key()
        .to_owned()
}

fn ed25519_identity(seed: u8) -> account::SignerIdentity {
    let PublicKey::ED25519(key) = public_key(seed) else {
        panic!("expected Ed25519 key");
    };
    account::SignerIdentity::Ed25519(key.into())
}

fn wallet(seed: u8) -> LocalWallet {
    let secret_key = SecretKey::from_bytes(&[seed; 32]).unwrap();
    LocalWallet::new(LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519).unwrap())
}

fn multisig_wallet() -> (LocalWallet, milon_crypto::Address) {
    let multisig_owner = milon_crypto::Address::from_bytes(&[9; 20]).unwrap();
    let first_signer = LocalSigner::from_secret_key(
        SecretKey::from_bytes(&[7; 32]).unwrap(),
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();
    let second_signer = LocalSigner::from_secret_key(
        SecretKey::from_bytes(&[8; 32]).unwrap(),
        SignatureAlgorithm::Ed25519,
    )
    .unwrap();
    let wallet = LocalWallet::new_multisig(
        multisig_owner,
        vec![
            MultisigSlot::new(0, first_signer),
            MultisigSlot::new(1, second_signer),
        ],
        2,
    )
    .unwrap();
    (wallet, multisig_owner)
}

#[path = "chain_aware_signing/voted.rs"]
mod voted;

#[tokio::test]
async fn list_account_signers_batches_all_owners_in_one_view_call() {
    let transport = ChainAwareTransport::default();
    let view_calls = Arc::clone(&transport.view_calls);
    let viewed_instruction_counts = Arc::clone(&transport.viewed_instruction_counts);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().connect_client(client);
    let owners = vec![wallet(7).default_account(), wallet(8).default_account()];

    let results = provider
        .list_accounts_signers(owners)
        .await
        .expect("batch signer list");

    assert_eq!(results.len(), 2);
    assert_eq!(view_calls.load(Ordering::SeqCst), 1);
    assert_eq!(viewed_instruction_counts.lock().unwrap().as_slice(), &[2],);
}

fn mixed_signer_list(threshold: u8) -> AccountSignerList {
    (
        account::Account {
            bitmap: Bitmap64::from_raw((1 << 1) | (1 << 6)),
            weight: 4,
            threshold,
            last_modified_block: 0,
        },
        vec![(ed25519_identity(8), 1, 3), (ed25519_identity(7), 6, 1)],
    )
}

#[tokio::test]
async fn submit_uses_the_local_signer_index_in_a_mixed_account() {
    let wallet = wallet(7);
    let owner = wallet.default_account();
    let transport =
        ChainAwareTransport::default().with_signer_results(vec![Ok(mixed_signer_list(1))]);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    provider.ensure_account().await.unwrap();

    let submitted = submitted.lock().unwrap();
    let signature = &submitted[0].signatures()[0].1;
    assert_eq!(signature.pubkey, None);
    assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 6));
    assert_eq!(submitted[0].payer, Some(owner));
}

#[tokio::test]
async fn submit_rejects_a_threshold_that_requires_an_unavailable_signer() {
    let wallet = wallet(7);
    let owner = wallet.default_account();
    let transport =
        ChainAwareTransport::default().with_signer_results(vec![Ok(mixed_signer_list(2))]);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);

    let error = provider.ensure_account().await.unwrap_err();
    let milon_client::AppProviderError::Provider(ProviderError::Filler { source, .. }) = error
    else {
        panic!("expected wallet filler failure, got {error:?}");
    };
    assert!(matches!(
        source.downcast_ref::<WalletError>(),
        Some(WalletError::InsufficientSignerWeight { owner: actual, available: 1, threshold: 2 })
            if *actual == owner
    ));
    assert!(submitted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn multisig_hongbao_claim_self_pays_with_one_current_member() {
    use milon_client::{MethodProvider, hongbao};
    use milon_primitives::{AccountSignature, AnySigner};

    let (wallet, owner) = multisig_wallet();
    let transport = ChainAwareTransport::default().with_signer_results(vec![Ok((
        account::Account {
            bitmap: Bitmap64::from_raw((1 << 4) | (1 << 9)),
            weight: 3,
            threshold: 3,
            last_modified_block: 0,
        },
        vec![(ed25519_identity(7), 4, 1), (ed25519_identity(8), 9, 2)],
    ))]);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
    provider
        .send_method(hongbao::ClaimHongbao {
            claimant: AnySigner::new(owner),
            hongbao_id: owner,
        })
        .await
        .unwrap();

    let submitted = submitted.lock().unwrap();
    let tx = &submitted[0];
    assert_eq!(tx.payer, None);
    let [(signer, signature)] = tx.signatures() else {
        panic!("expected only the claimant's authorization");
    };
    assert_eq!(*signer, owner);
    assert_eq!(signature.auth_bit, AccountSignature::auth_ix_and_payer(0));
    assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 9));
    assert_eq!(signature.signatures.len(), 1);
}

#[tokio::test]
async fn sponsor_rejects_account_authorization_that_needs_two_members() {
    use milon_client::token;
    use milon_local_wallet::{AccountAuthorization, SigningPlan};
    use milon_primitives::Signer as ChainSigner;
    use milon_provider::TransactionRequest;

    let (wallet, owner) = multisig_wallet();
    let transport = ChainAwareTransport::default().with_signer_results(vec![Ok((
        account::Account {
            bitmap: Bitmap64::from_raw(3),
            weight: 2,
            threshold: 2,
            last_modified_block: 0,
        },
        vec![(ed25519_identity(7), 0, 1), (ed25519_identity(8), 1, 1)],
    ))]);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
    let plan =
        SigningPlan::without_default_payer().authorize(AccountAuthorization::new(owner, vec![0]));
    let request = TransactionRequest::from_method(token::ClaimFaucet {
        claimer: ChainSigner::new(owner),
    })
    .unwrap()
    .with_signing_plan(plan);

    let error = provider.send_transaction(request).await.unwrap_err();
    assert!(error.to_string().contains("one current signature"));
    assert!(submitted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn submit_uses_pubkey_when_account_is_missing() {
    let wallet = wallet(7);
    let public_key = public_key(7);
    let transport = ChainAwareTransport::default().with_signer_results(vec![Err(ApiFailure {
        code: Some(256),
        message: "account not found".into(),
        data: None,
    })]);
    let view_calls = Arc::clone(&transport.view_calls);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    provider.ensure_account().await.unwrap();

    let submitted = submitted.lock().unwrap();
    let signature = &submitted[0].signatures()[0].1;
    assert_eq!(signature.pubkey, Some(public_key));
    assert!(signature.sig_bit.is_empty());
    assert_eq!(view_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn submit_does_not_send_transaction_after_non_not_found_view_error() {
    let wallet = wallet(7);
    let transport = ChainAwareTransport::default().with_signer_results(vec![Err(ApiFailure {
        code: Some(300),
        message: "unexpected account failure".into(),
        data: None,
    })]);
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    let result = provider.ensure_account().await;

    assert!(result.is_err());
    assert!(submitted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn submit_rejects_mismatched_batch_result_count() {
    let wallet = wallet(7);
    let transport = ChainAwareTransport::default().with_signer_results(Vec::new());
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);

    let result = provider.ensure_account().await;

    assert!(result.is_err());
    assert!(submitted.lock().unwrap().is_empty());
}

// #[tokio::test]
// async fn wallet_provider_signs_instructions_with_chain_signer_positions() {
//     let wallet = wallet(7);
//     let owner = wallet.default_account();
//     let signer_list = (
//         account::Account {
//             bitmap: Bitmap64::from_raw(1 << 6),
//             weight: 1,
//             threshold: 1,
//         },
//         vec![(public_key(7), 6, 1)],
//     );
//     let transport = ChainAwareTransport::default().with_signer_results(vec![Ok(signer_list)]);
//     let chain_head_calls = Arc::clone(&transport.chain_head_calls);
//     let view_calls = Arc::clone(&transport.view_calls);
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//     let provider = ProviderBuilder::new().connect_client(client);
//     let wallet_provider = WalletProvider::from_provider(provider, wallet);
//     let instructions = vec![
//         PackedInstruction::from(vec![1, 2, 3]),
//         PackedInstruction::from(vec![4, 5, 6]),
//     ];
//     let plan = SigningPlan::new(owner)
//         .authorize(AccountAuthorization::new(owner, vec![0, 1]).with_payer());
//
//     let transaction = wallet_provider
//         .sign_instructions(instructions.clone(), plan, 789)
//         .await
//         .expect("sign instructions");
//
//     assert_eq!(transaction.chain_id(), ChainId::new(900_000_001));
//     assert_eq!(transaction.stamp(), 789);
//     assert_eq!(transaction.payer, Some(owner));
//     assert_eq!(transaction.instructions, instructions);
//     let signature = &transaction.signatures()[0].1;
//     assert_eq!(signature.pubkey, None);
//     assert_eq!(signature.sig_bit, Bitmap64::from_raw(1 << 6));
//     assert!(signature.authorizes_ix(0));
//     assert!(signature.authorizes_ix(1));
//     assert!(signature.authorizes_payer());
//     assert_eq!(chain_head_calls.load(Ordering::SeqCst), 1);
//     assert_eq!(view_calls.load(Ordering::SeqCst), 1);
//     assert!(submitted.lock().unwrap().is_empty());
// }
//
// #[tokio::test]
// async fn wallet_provider_sign_instructions_propagates_signer_lookup_error() {
//     let wallet = wallet(7);
//     let owner = wallet.default_account();
//     let transport = ChainAwareTransport::default().with_signer_results(vec![Err(TxErrorResp {
//         code: 300,
//         message: "unexpected account failure".into(),
//         data: Vec::new(),
//     })]);
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//     let provider = ProviderBuilder::new().connect_client(client);
//     let wallet_provider = WalletProvider::from_provider(provider, wallet);
//     let plan =
//         SigningPlan::new(owner).authorize(AccountAuthorization::new(owner, vec![0]).with_payer());
//
//     let result = wallet_provider
//         .sign_instructions(vec![PackedInstruction::from(vec![1])], plan, 789)
//         .await;
//
//     assert!(matches!(
//         result,
//         Err(AppProviderError::AccountSignerLookup { code: 300, .. })
//     ));
//     assert!(submitted.lock().unwrap().is_empty());
// }
