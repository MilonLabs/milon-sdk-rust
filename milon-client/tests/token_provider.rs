use bytes::Bytes;
use futures_util::future::Ready;
use milon_client::{MilonProviderBuilderExt, TokenProviderExt, account, token};
use milon_crypto::{Address, PublicKey, secretkey::SecretKey};
use milon_idl_core::Method as IdlMethod;
use milon_local_wallet::{LocalSigner, LocalWallet, SignatureAlgorithm, Signer};
use milon_primitives::{
    AccountSignature, Bitmap64, ChainHead, ChainId, PackedInstruction, Signer as ChainSigner,
    Transaction, TxHash,
};
use milon_provider::ProviderBuilder;
use milon_rpc_client::RpcClient;
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    sync::{Arc, Mutex},
    task::{Context, Poll},
};
use tower::Service;

#[derive(Clone, Default)]
struct TokenTransport {
    submitted: Arc<Mutex<Vec<Transaction>>>,
}

impl Service<RequestPacket> for TokenTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let bytes = match request.method {
            Method::ChainHead => {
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
            Method::View => {
                let instruction = postcard::from_bytes(&request.body).expect("decode view");
                view_payload(&instruction)
            },
            Method::BatchView => batch_view_response(&request.body),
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
        59285 | 64893 | 43638 | 35429 | 29892 => {
            postcard::to_allocvec(&42_u64).expect("encode amount")
        },
        7880 => postcard::to_allocvec(&metadata()).expect("encode metadata"),
        43186 => postcard::to_allocvec(&compliance_config()).expect("encode compliance"),
        24766 => postcard::to_allocvec(&(
            account::Account {
                bitmap: Bitmap64::from_raw(1),
                weight: 1,
                threshold: 1,
                last_modified_block: 0,
            },
            vec![(wallet().1, 0_u8, 1_u8)],
        ))
        .expect("encode account signer list"),
        other => panic!("unexpected view discriminator: {other}"),
    }
}

fn batch_view_response(body: &[u8]) -> Vec<u8> {
    let instructions: Vec<PackedInstruction> =
        postcard::from_bytes(body).expect("decode batch view");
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
        instructions
            .iter()
            .map(|instruction| Ok(view_payload(instruction)))
            .collect()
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

fn address(seed: [u8; 32]) -> Address {
    let secret_key = SecretKey::from_bytes(&seed).expect("fixed address");
    Address::from_public_key(&secret_key.ed25519_public())
}

fn metadata() -> token::Metadata {
    token::Metadata {
        name: "Milon".to_owned(),
        symbol: "MLN".to_owned(),
        decimals: 9,
        icon: "https://milon.com/icon.png".to_owned(),
        uri: "https://milon.com/token.json".to_owned(),
    }
}

fn compliance_config() -> token::Compliance {
    token::Compliance {
        mode: token::ComplianceMode::All,
        requirements: vec!["kyc".to_owned()],
    }
}

#[tokio::test]
async fn token_ownership_and_mint_writes_submit_generated_instructions() {
    let transport = TokenTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (wallet, _) = wallet();
    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_client(client);
    let token_signer = ChainSigner::new(address([1; 32]));
    let owner = address([2; 32]);
    let token_address = address([5; 32]);

    provider
        .create_token(*token_signer.address(), metadata())
        .await
        .expect("create token");
    provider
        .abandon_owner(token_address)
        .await
        .expect("abandon owner");
    provider
        .transfer_owner(token_address, owner)
        .await
        .expect("transfer owner");
    provider
        .abandon_freezer(token_address)
        .await
        .expect("abandon freezer");
    provider
        .transfer_freezer(token_address, owner)
        .await
        .expect("transfer freezer");
    provider.mint(token_address, owner, 7).await.expect("mint");
    provider
        .mint_batch(token_address, vec![owner], vec![7])
        .await
        .expect("mint batch");

    let submitted = submitted.lock().expect("submitted transaction lock");
    assert_eq!(submitted.len(), 7);
    assert_eq!(submitted[0].instructions(), &[token::Create {
        token: ChainSigner::new(wallet.default_account()),
        owner: *token_signer.address(),
        metadata: metadata(),
    }
    .pack()
    .expect("pack create")]);
}

#[tokio::test]
async fn token_owner_lookup_uses_only_the_default_wallet_account() {
    let transport = TokenTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (mut wallet, _) = wallet();
    let signer_b = local_signer([8; 32]);
    let signer_c = local_signer([9; 32]);
    wallet.register_signer(signer_b).expect("register signer b");
    wallet.register_signer(signer_c).expect("register signer c");
    let signer_a_address = wallet.default_account();
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);

    provider
        .abandon_owner(address([5; 32]))
        .await
        .expect("submit abandon owner");

    let submitted = submitted.lock().expect("submitted transaction lock");
    let transaction = &submitted[0];
    let [(owner, signature)] = transaction.signatures() else {
        panic!("expected only the token owner's authorization");
    };
    assert_eq!(transaction.payer, Some(signer_a_address));
    assert_eq!(*owner, signer_a_address);
    assert_eq!(signature.auth_bit, AccountSignature::auth_ix_and_payer(0));
}

// #[tokio::test]
// async fn token_transfer_and_allowance_writes_submit_generated_instructions() {
//     let transport = TokenTransport::default();
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//
//     let (wallet, _) = wallet();
//     let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
//
//     let owner = address([2; 32]);
//     let holder = address([3; 32]);
//     let spender = address([4; 32]);
//     let token_address = address([5; 32]);
//
//     provider
//         .burn(ChainSigner::new(holder), token_address, 7)
//         .await
//         .expect("burn");
//     provider
//         .transfer(ChainSigner::new(holder), token_address, owner, 7)
//         .await
//         .expect("transfer");
//     provider
//         .transfer_with_tag(ChainSigner::new(holder), token_address, owner, 7, 99)
//         .await
//         .expect("transfer with tag");
//     provider
//         .transfer_batch(ChainSigner::new(holder), token_address, vec![owner], vec![
//             7,
//         ])
//         .await
//         .expect("transfer batch");
//     provider
//         .freeze(token_address, holder, 7)
//         .await
//         .expect("freeze");
//     provider
//         .unfreeze(token_address, holder, 7)
//         .await
//         .expect("unfreeze");
//     provider
//         .approve(ChainSigner::new(owner), token_address, spender, 7)
//         .await
//         .expect("approve");
//     provider
//         .revoke(ChainSigner::new(owner), token_address, spender)
//         .await
//         .expect("revoke");
//     provider
//         .transfer_from(ChainSigner::new(spender), token_address, owner, 7)
//         .await
//         .expect("transfer from");
//     provider
//         .set_icon(token_address, "https://milon.com/icon.png".to_owned())
//         .await
//         .expect("set icon");
//
//     let submitted = submitted.lock().expect("submitted transaction lock");
//     assert_eq!(submitted.len(), 10);
//     assert_eq!(submitted[2].instructions(), &[token::TransferWithTag {
//         from: ChainSigner::new(holder),
//         token: token_address,
//         to: owner,
//         amount: 7,
//         tag: 99,
//     }
//     .pack()
//     .expect("pack transfer with tag")]);
// }

#[tokio::test]
async fn token_compliance_and_faucet_writes_submit_generated_instructions() {
    let transport = TokenTransport::default();
    let submitted = Arc::clone(&transport.submitted);
    let client = RpcClient::builder().transport(transport, false);
    let (mut wallet, _) = wallet();
    let issuer = local_signer([1; 32]);
    let token_signer = ChainSigner::new(issuer.address());
    let payer = wallet.default_account();
    wallet.register_signer(issuer).unwrap();
    let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
    let owner = address([2; 32]);
    let token_address = address([5; 32]);

    provider
        .create_token_with_compliance(token_signer, owner, metadata(), "kyc".to_owned())
        .await
        .expect("create token with compliance");
    provider
        .set_compliance_mode(token_address, token::ComplianceMode::Any)
        .await
        .expect("set compliance mode");
    provider
        .add_compliance_requirement(token_address, vec!["kyc".to_owned()])
        .await
        .expect("add compliance requirement");
    provider
        .remove_compliance_requirement(token_address, vec!["kyc".to_owned()])
        .await
        .expect("remove compliance requirement");
    provider
        .clear_compliance_requirements(token_address)
        .await
        .expect("clear compliance requirements");
    provider.claim_faucet().await.expect("claim faucet");

    let submitted = submitted.lock().expect("submitted transaction lock");
    assert_eq!(submitted.len(), 6);
    assert_eq!(discriminator(&submitted[0].instructions()[0]), 62196);
    let [(issuer, business), (gas_owner, payment)] = submitted[0].signatures() else {
        panic!("expected separate token issuer and default gas payer");
    };
    assert_eq!(issuer, token_signer.address());
    assert_eq!(business.auth_bit, AccountSignature::auth_ix(0));
    assert_eq!(*gas_owner, payer);
    assert_eq!(payment.auth_bit, AccountSignature::auth_payer());
    assert_eq!(discriminator(&submitted[5].instructions()[0]), 63796);
    assert_eq!(submitted[5].payer, None);
    assert_eq!(
        submitted[5].signatures()[0].1.auth_bit,
        AccountSignature::auth_ix(0)
    );
}

#[tokio::test]
async fn token_view_methods_decode_typed_outputs() {
    let client = RpcClient::builder().transport(TokenTransport::default(), false);
    let provider = ProviderBuilder::new().connect_client(client);
    let token_address = address([5; 32]);
    let owner = address([2; 32]);
    let spender = address([4; 32]);

    assert_eq!(
        provider
            .balance_of(token_address, owner)
            .await
            .expect("balance"),
        42
    );
    assert_eq!(
        provider
            .frozen_of(token_address, owner)
            .await
            .expect("frozen"),
        42
    );
    assert_eq!(
        provider
            .approval_of(token_address, owner, spender)
            .await
            .expect("approval"),
        42
    );
    assert_eq!(
        provider
            .total_supply(token_address)
            .await
            .expect("total supply"),
        42
    );
    assert_eq!(
        provider.metadata(token_address).await.expect("metadata"),
        metadata()
    );
    assert_eq!(
        provider
            .compliance_config(token_address)
            .await
            .expect("compliance config"),
        compliance_config()
    );
    assert_eq!(
        provider
            .faucet_cooldown_remaining(owner)
            .await
            .expect("cooldown"),
        42
    );
}

// #[tokio::test]
// async fn mil_token_methods_default_to_mil_token_address() {
//     let transport = TokenTransport::default();
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//     let (wallet, _) = wallet();
//     let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
//     let owner = address([2; 32]);
//     let holder = address([3; 32]);
//     let spender = address([4; 32]);
//
//     provider
//         .mil_transfer(ChainSigner::new(holder), owner, 7)
//         .await
//         .expect("mil transfer");
//     provider
//         .mil_transfer_batch(ChainSigner::new(holder), vec![owner], vec![7])
//         .await
//         .expect("mil transfer batch");
//     provider
//         .mil_transfer_from(ChainSigner::new(spender), owner, 7)
//         .await
//         .expect("mil transfer from");
//
//     assert_eq!(
//         provider.mil_balance_of(owner).await.expect("mil balance"),
//         42
//     );
//     assert_eq!(
//         provider.mil_metadata().await.expect("mil metadata"),
//         metadata()
//     );
//
//     let submitted = submitted.lock().expect("submitted transaction lock");
//     assert_eq!(submitted[0].instructions(), &[token::Transfer {
//         from: ChainSigner::new(holder),
//         token: NATIVE_TOKEN,
//         to: owner,
//         amount: 7,
//     }
//     .pack()
//     .expect("pack mil transfer")]);
//     assert_eq!(submitted[1].instructions(), &[token::TransferBatch {
//         from: ChainSigner::new(holder),
//         token: NATIVE_TOKEN,
//         to: vec![owner],
//         amount: vec![7],
//     }
//     .pack()
//     .expect("pack mil transfer batch")]);
//     assert_eq!(submitted[2].instructions(), &[token::TransferFrom {
//         spender: ChainSigner::new(spender),
//         token: NATIVE_TOKEN,
//         from: owner,
//         amount: 7,
//     }
//     .pack()
//     .expect("pack mil transfer from")]);
// }

// #[tokio::test]
// async fn wallet_provider_mil_transfer_uses_bound_wallet() {
//     let transport = TokenTransport::default();
//     let submitted = Arc::clone(&transport.submitted);
//     let client = RpcClient::builder().transport(transport, false);
//     let (wallet, _) = wallet();
//     let provider = ProviderBuilder::new().wallet(wallet).connect_client(client);
//     let receiver = address([2; 32]);
//     // let wallet_account = wallet.default_account();
//     // let signed_provider = WalletProvider::from_provider(provider, wallet);
//
//     provider
//         .mil_transfer(receiver, 7)
//         .await
//         .expect("mil transfer");
//
//     let submitted = submitted.lock().expect("submitted transaction lock");
//     assert_eq!(submitted.len(), 1);
//     assert_eq!(submitted[0].payer, Some(wallet_account));
//     assert_eq!(submitted[0].instructions(), &[token::Transfer {
//         from: ChainSigner::new(wallet_account),
//         token: NATIVE_TOKEN,
//         to: receiver,
//         amount: 7,
//     }
//     .pack()
//     .expect("pack mil transfer")]);
// }
