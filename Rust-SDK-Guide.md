# Milon Rust SDK Usage Guide

This guide is for Rust developers who use Milon RPC, build and sign transactions, run view queries, or call the Token and Account applications. The examples use public SDK APIs. Substitute the RPC endpoints, accounts, and token addresses for your network.

> **Security note.** Keep private keys, mnemonics, and signatures in a protected runtime environment. The fixed seeds, sample mnemonics, and addresses in this guide are for demonstration only. Never use them for production assets.

## 1. Dependencies and Provider Setup

### 1.1 Dependencies

The Milon SDK crates are version `0.1.0` and have `publish = false` in their Cargo manifests. Add these Git dependencies to your application's `Cargo.toml` to use the SDK from GitHub. The `milon_crypto` entry uses the same Git tag as the SDK so both resolve the same key and address types.

```toml
[dependencies]
milon-client = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_idl_core = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_idl_macro = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_local_wallet = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_primitives = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_provider = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_rpc_client = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_transport = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0" }
milon_crypto = { git = "https://github.com/MilonLabs/milon-crates.git", tag = "v0.1.0" }
blst = "0.3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }
url = "2"
```

### 1.2 Recommended Provider Setup

The examples below use this `build_provider` function to build a provider for queries and requests without a terminal wallet filler.

```rust
use milon_client::reliable_transport;
use milon_provider::{FillProvider, NoTerminal, Provider, ProviderBuilder, RecommendedFillers, RootProvider};
use milon_rpc_client::RpcClient;
use milon_transport::http::HttpInvokeTransport;
use std::error::Error;
use url::Url;

pub type AppProvider = FillProvider<RecommendedFillers, NoTerminal, RootProvider>;

pub fn build_provider(rpc_url: &str) -> Result<AppProvider, Box<dyn Error>> {
    let url = Url::parse(rpc_url)?;
    let transport = HttpInvokeTransport::new(url);
    let client = RpcClient::builder()
        .transport(reliable_transport(transport), false);

    Ok(ProviderBuilder::new().connect_client(client))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let provider = build_provider("http://127.0.0.1:6280/v1/rpc")?;
    let _chain_id = provider.chain_id().await?;
    println!("provider is ready");
    Ok(())
}
```

`ProviderBuilder::new()` enables `ChainIdFiller` and `StampFiller` by default. These fillers populate `TransactionRequest` and leave view calls untouched. `ProviderBuilder::default()` starts with an empty filler stack. Use `.with_recommended_fillers()` to enable the recommended fillers or `.disable_recommended_fillers()` to disable them.

### 1.3 Timeouts and Retries

The SDK recommends using `milon_client::reliable_transport`.

- Each RPC request has a total timeout of 10 seconds across all attempts. A timeout returns `TransportError::Timeout`.
- By default, up to five retries are allowed, for a maximum of six attempts.
- Retries use exponential backoff.
- The transport retries unavailable connections, transport timeouts, HTTP 408, HTTP 429, and HTTP 5xx responses.
- Wire encoding and decoding errors, custom application errors, and other deterministic failures are returned immediately.

```rust
let transport = HttpInvokeTransport::new(Url::parse(rpc_url)?);
let client = RpcClient::builder()
    .transport(reliable_transport(transport), false);
let provider = ProviderBuilder::new().connect_client(client);
```

`reliable_transport` sets `RPC_REQUEST_TIMEOUT` to 10 seconds and `DEFAULT_RETRY_TIMES` to 5. To customize the retry count, compose the transport with `milon_client::ClientRetryPolicy::new(n)` as the Tower retry policy. Apply the timeout around the entire retry service so it bounds the full RPC operation. Queries are usually safe to retry. Before retrying a failed transaction submission, consider its idempotency and check its status by hash.

All provider examples below obtain `provider` from `build_provider` and reuse that connection.

### Multi-endpoint queries

Build one transport per URL and pass the collection to `FailoverTransport`. Use `HttpInvokeTransport::bounded` for an explicit response size limit, or `GrpcInvokeTransport::connect_lazy` with the `grpc` feature for gRPC Invoke.

```rust
use milon_client::endpoints::FailoverTransport;
use std::time::Duration;

let transports = rpc_urls.iter()
    .map(|url| -> Result<_, Box<dyn std::error::Error>> {
        Ok(HttpInvokeTransport::bounded(Url::parse(url)?, 4 * 1024 * 1024)?)
    })
    .collect::<Result<Vec<_>, _>>()?;
let transport = FailoverTransport::new(transports, Duration::from_secs(12))?;
let client = RpcClient::builder().transport(transport, false);
let provider = ProviderBuilder::new().connect_client(client);
```

`FailoverTransport` rotates in configured order after retryable read errors. Submit methods make a single attempt. Use `EndpointPool` directly when multiple calls need to share the same peer. Run the whole read in the closure passed to `EndpointPool::run` so each retry starts from the beginning.

Use `EndpointPool::independent` for workers that share transport connections but need their own endpoint rotation, such as a block scanner running alongside interactive views.

An application that also consumes the V2 gRPC block stream can obtain a clone of the Invoke channel with `GrpcInvokeTransport::channel()` for its stream adapter.

For block consumers, `milon_client::evidence::CommittedBlock` retains all header commitments. Verify the header with the expected chain ID and height, and call `verify_transactions` with the canonical history slices in transaction-index order before persisting the block.

### 1.4 Using gRPC

gRPC and HTTP use the same `RpcClient` and `Provider` APIs. Their transport setup differs. gRPC uses unary postcard-over-gRPC calls, typically on port `50051`. HTTP sends requests through `HttpInvokeTransport`, typically to the `/v1/rpc` endpoint.

To use gRPC, replace these two entries in the dependency list above to enable the `grpc` feature.

```toml
[dependencies]
milon-client = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0", features = ["grpc"] }
milon_transport = { git = "https://github.com/MilonLabs/milon-sdk-rust.git", tag = "v0.1.0", features = ["grpc"] }
```

The following example shows the full gRPC setup. An optional startup health check confirms that the node's versioned gRPC service is serving.

```rust
use milon_client::reliable_grpc_transport;
use milon_provider::{Provider, ProviderBuilder};
use milon_rpc_client::RpcClient;
use milon_transport::grpc::{
    GrpcHealthClient, GrpcInvokeTransport, GrpcTransportConfig, HealthStatus,
};
use std::{env, error::Error, time::Duration};

const DEFAULT_GRPC_URL: &str = "http://127.0.0.1:50051";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let endpoint = env::var("MILON_GRPC_URL")
        .unwrap_or_else(|_| DEFAULT_GRPC_URL.to_owned());
    let config = build_grpc_config(endpoint)?;

    let health = GrpcHealthClient::connect(config.clone()).await?;
    let health_status = health.check_rpc().await?;
    if health_status != HealthStatus::Serving {
        return Err(std::io::Error::other(format!(
            "Milon gRPC RPC service is not serving: {health_status:?}"
        ))
        .into());
    }

    // Only transport setup differs. The RpcClient and Provider APIs are the same as for HTTP.
    let transport = GrpcInvokeTransport::connect(config).await?;
    let client = RpcClient::builder()
        .transport(reliable_grpc_transport(transport), false);
    let provider = ProviderBuilder::new().connect_client(client);

    let chain_head = provider.get_chain_head().await?;
    println!("chain_id: {}", chain_head.chain_id.get());
    println!("block_height: {}", chain_head.block_height);
    println!("block_hash: {}", chain_head.block_hash);
    Ok(())
}

fn build_grpc_config(endpoint: String) -> Result<GrpcTransportConfig, Box<dyn Error>> {
    let mut config = GrpcTransportConfig::new(endpoint)
        .with_connect_timeout(Duration::from_secs(5))
        .with_request_timeout(Duration::from_secs(10))
        .with_read_timeout(Duration::from_secs(10))
        .with_simulation_timeout(Duration::from_secs(20))
        .with_submit_timeout(Duration::from_secs(30))
        .with_max_concurrent_requests(64)
        .with_http2_keep_alive_interval(Some(Duration::from_secs(30)));

    if let Ok(path) = env::var("MILON_GRPC_CA_FILE") {
        config = config.with_tls_ca(std::fs::read(path)?);
    }
    if let Ok(domain) = env::var("MILON_GRPC_TLS_DOMAIN") {
        config = config.with_tls_domain(domain);
    }

    Ok(config)
}
```

To enable TLS, use an `https://` endpoint. Set `MILON_GRPC_CA_FILE` if you need a custom CA certificate, and set `MILON_GRPC_TLS_DOMAIN` if you need to override the TLS server name.

```text
MILON_GRPC_URL=https://dev-api-grpc.milonlabs.com:443
MILON_GRPC_CA_FILE=/path/to/ca.pem
MILON_GRPC_TLS_DOMAIN=dev-api-grpc.milonlabs.com
```

The following table compares gRPC and HTTP setup.

| Item | HTTP RPC | gRPC RPC |
| --- | --- | --- |
| transport | `HttpInvokeTransport::new(Url::parse(rpc_url)?)` | `GrpcInvokeTransport::connect(GrpcTransportConfig::new(endpoint)).await?` |
| Reliable transport wrapper | `reliable_transport(transport)` | `reliable_grpc_transport(transport)` |
| `RpcClient` setup | `RpcClient::builder().transport(..., false)` | Same |
| `Provider` setup | `ProviderBuilder::new().connect_client(client)` | Same |
| Provider calls | `provider.get_chain_head()`, `call`, `multicall`, transaction submission, and others | Same |
| Connection setup | Synchronous `HttpInvokeTransport::new` | Asynchronous `GrpcInvokeTransport::connect` |

To switch to gRPC, replace the transport and reliability wrapper and await the gRPC connection. Queries, simulation, filling, signing, and transaction submission use the same provider APIs. Wrap each transport setup in its own `build_provider` function so application code can depend on the shared provider types and traits.

### 1.4 Node and Validator Queries

With `milon_provider::Provider` in scope, use these methods over HTTP or gRPC:

| Method | Result |
|---|---|
| `provider.node_capability().await?` (30) | Upgrade capabilities and diagnostics for the queried node. |
| `provider.get_epoch_info(None).await?` (35) | Current committed epoch and its validator set. Pass `Some(epoch)` to query a specific epoch. |
| `provider.validator_locations().await?` (300) | Known validator locations. The node may return an empty list, and individual locations may have missing GeoIP fields. |

### Adapting to Milon `5fdb258b`

- Regenerate calls against the current IDLs. Hongbao creation uses `CreateHongbao` with a prize, allocation, eligibility, and claim window. Social invitations use `JoinByInvitation` and require both signers.
- Identity credential IDs are 16-byte values in generated instructions. The existing Token provider convenience methods accept their Base58 encoding. Resolve an ID with the Identity `CredentialId` view.
- Native PDA derivation uses the updated address layout for both seed sizes. Recalculate addresses for the new genesis and use the chain's returned addresses for historical records.
- The default IDL index follows the default node build. The standalone Demo binding is available for development nodes built with Demo enabled.

## 2. LocalWallet and Signing

### 2.1 Single-Signer Transactions

`LocalWallet::new` takes a `LocalSigner` and uses its address as the default account. The SDK supports `Ed25519`, `Secp256k1`, `Bls12381`, and `FnDsa512`. Create a signer with `LocalSigner::from_secret_key` or `LocalSigner::random`.

```rust
use milon_crypto::secretkey::SecretKey;
use milon_local_wallet::{LocalSigner, LocalWallet, SignatureAlgorithm};

let secret_key = SecretKey::new_pure();
let signer = LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519)?;
let wallet = LocalWallet::new(signer);

println!("default account: {}", wallet.default_account());
println!("public key: {}", wallet.default_public_key()?.to_bs58());
```

For a `Transaction` that already has a `chain_id`, `stamp`, payer, and instructions, sign it directly.

```rust
let mut transaction = Transaction::new_with_stamp(
    chain_id,
    stamp,
    Some(wallet.default_account()),
    instructions,
);
wallet.sign_transaction(&mut transaction)?;
```

`sign_transaction` authorizes all instructions by default and uses the default account as the payer. Use `SigningPlan` to control authorization for individual instructions.

### 2.2 SigningPlan and Multisig

`AccountAuthorization` associates an account with the zero-based instruction indices it signs. Set the transaction payer with `SigningPlan::new(payer)` and add authorizations with `.authorize(...)`.

```rust
use milon_local_wallet::{AccountAuthorization, LocalWallet, SigningPlan};

let plan = SigningPlan::new(payer)
    .authorize(AccountAuthorization::new(account_a, vec![0, 2]))
    .authorize(AccountAuthorization::new(account_b, vec![1]));

let mut transaction = Transaction::new_with_stamp(
    chain_id,
    stamp,
    Some(payer),
    instructions,
);

let prepared = wallet.prepare_signing_plan(plan, account_snapshots)?;
wallet.sign_transaction_with_plan(&mut transaction, &prepared)?;
```

In this example, `account_snapshots` contains signer, weight, and threshold information resolved from on-chain accounts. A wallet with ordinary single-signer accounts can call `wallet.sign_transaction` directly. With `FillProvider`, `WalletFiller` resolves on-chain accounts for the `SigningPlan`.

Use `MultisigSlot` to configure an off-chain multisig account.

```rust
use milon_local_wallet::{LocalSigner, LocalWallet, MultisigSlot};

let owner = local_owner.address();
let slots = vec![
    MultisigSlot::with_weight(0, 1, local_owner),
    MultisigSlot::with_weight(1, 2, signer_b),
    MultisigSlot::with_weight(2, 3, signer_c),
];
let wallet = LocalWallet::new_multisig(owner, slots, 3)?;
```

The threshold is the total weight required for authorization. The wallet builds the multisig information from the account's signer slots. The on-chain slots, weights, and threshold determine which combinations of signatures are valid.

### 2.3 Cross-Signing Multiple Instructions

A transaction can contain multiple instructions with different accounts authorizing each. This setup works for transactions that combine transfers, application initialization, and batch operations.

```rust
use milon_client::{self as sdk, demo, token};
use milon_crypto::{Address, secretkey::SecretKey};
use milon_idl_core::{Method, Signer as InstructionSigner};
use milon_local_wallet::{AccountAuthorization, LocalSigner, LocalWallet, SignatureAlgorithm, SigningPlan};
use milon_primitives::{PackedInstruction, TransactionRequest};
use milon_provider::FillProvider;

fn build_cross_signed_request() -> Result<(TransactionRequest, LocalWallet), Box<dyn std::error::Error>> {
    let signer_a = local_ed25519_signer(12)?;
    let signer_b = local_ed25519_signer(2)?;
    let signer_c = local_ed25519_signer(3)?;
    let signer_d = local_ed25519_signer(4)?;
    let account_a = signer_a.address();
    let account_b = signer_b.address();
    let account_c = signer_c.address();
    let account_d = signer_d.address();

    let pool_secret = SecretKey::new_pure();
    let pool = Address::from_public_key(&pool_secret.ed25519_public());
    let recipient = Address::from_bytes(&[11; 20])?;

    let instructions: Vec<PackedInstruction> = vec![
        transfer(account_a, sdk::mil_token_address(), account_b)?, // IX 0: A
        transfer(account_b, sdk::mil_token_address(), account_c)?, // IX 1: B
        demo::InitPool {
            pool: InstructionSigner::new(pool),
            label: "cross-sign demo".to_owned(),
        }.pack()?, // IX 2: pool
        demo::BatchCredit {
            pool,
            recipients: vec![recipient],
            amount: 42,
        }.pack()?, // IX 3: pool
        transfer(account_c, sdk::mil_token_address(), account_d)?, // IX 4: C
        transfer(account_d, sdk::mil_token_address(), account_a)?, // IX 5: D
    ];

    let mut wallet = LocalWallet::new(signer_a);
    wallet.register_signer(signer_b)?;
    wallet.register_signer(signer_c)?;
    wallet.register_signer(signer_d)?;
    wallet.register_signer(LocalSigner::from_secret_key(
        pool_secret,
        SignatureAlgorithm::Ed25519,
    )?)?;

    let plan = SigningPlan::new(account_a)
        .authorize(AccountAuthorization::new(account_a, vec![0]))
        .authorize(AccountAuthorization::new(account_b, vec![1]))
        .authorize(AccountAuthorization::new(pool, vec![2, 3]))
        .authorize(AccountAuthorization::new(account_c, vec![4]))
        .authorize(AccountAuthorization::new(account_d, vec![5]));

    Ok((TransactionRequest::new(instructions)?.with_signing_plan(plan), wallet))
}
```

Use the actual instruction indices in `SigningPlan` and register signers for all authorizing owners. `FillProvider::fill` populates the chain ID and stamp before `WalletFiller` signs according to the plan.

```rust
let provider = build_provider(rpc_url)?;
let (request, wallet) = build_cross_signed_request()?;
let wallet_provider = provider.with_wallet_filler(milon_client::WalletFiller::new(wallet));
let sendable = wallet_provider.fill(request).await?;
```

### 2.4 Building and Signing a Transaction Manually

Without a terminal filler, the caller controls the transaction fields and signing order.

```rust
use milon_crypto::Address;
use milon_local_wallet::{LocalSigner, LocalWallet, Signer};
use milon_primitives::{ChainId, Transaction};
use milon_provider::Provider;

fn build_signed_transaction(
    chain_id: ChainId,
    stamp: u64,
    signer: LocalSigner,
) -> Result<Transaction, Box<dyn std::error::Error>> {
    let account = Address::from_public_key(signer.public_key());
    let wallet = LocalWallet::new(signer);
    let instructions = vec![
        claim_faucet(account)?,
        create_account(wallet.default_public_key()?)?,
    ];
    let mut transaction = Transaction::new_with_stamp(
        chain_id,
        stamp,
        Some(account),
        instructions,
    );
    wallet.sign_transaction(&mut transaction)?;
    Ok(transaction)
}

let transaction = build_signed_transaction(chain_id, stamp, signer)?;
let tx_hash = provider.submit_transaction(transaction).await?;
```

This flow is suitable for hardware wallets, remote signing services, or applications that serialize the final transaction before transmitting it.

## 3. Simulating, Filling, and Sending Transactions

### 3.1 simulate_transaction

`simulate_transaction` takes a final `Transaction` and returns the raw RPC response. Prepare all required fields before calling it, since simulation does not run `ChainIdFiller`, `StampFiller`, or `WalletFiller`. This example simulates a signed transaction.

```rust
let wallet_provider = provider.with_wallet_filler(
    milon_client::WalletFiller::new(wallet.clone()),
);
let sendable = wallet_provider.fill(request.clone()).await?;
let transaction = match sendable {
    milon_provider::SendableTransaction::Transaction(tx) => tx,
    milon_provider::SendableTransaction::Request(_) => {
        return Err("transaction is not signed".into());
    }
};

let raw_response = provider.simulate_transaction(transaction.clone()).await?;
let receipt = milon_client::decode_transaction_response(&raw_response)?;
println!("simulation receipt: {receipt:#?}");
```

After successful simulation, submit the same filled transaction.

```rust
let tx_hash = provider.submit_transaction(transaction).await?;
```

Passing the original request to `send_transaction` fills and signs it again, so the stamp or signatures may differ.

### 3.2 `submit_transaction` and `send_transaction`

Choose the entry point based on whether you already have a final transaction.

| Item | `Provider::submit_transaction` | `FillProvider::send_transaction` |
| --- | --- | --- |
| Input | Final `Transaction` | Incomplete `TransactionRequest` |
| Chain ID and stamp | Supplied by the caller | Populated by regular fillers |
| Payer and signing plan | Supplied by the caller | The request can supply them, and the wallet filler can resolve defaults |
| Signing | Submits the transaction as supplied | The terminal filler, usually `WalletFiller`, signs |
| Reuse after simulation | Submit the same final transaction | Passing the request runs the filling pipeline again |
| Use cases | Manual, hardware, or offline signing and resubmitting the same final bytes | Online wallets and direct write calls from application code |
| Failure | Rejects incomplete transactions at submission | Returns `IncompleteTransaction` without a terminal filler |

The following pseudocode shows how `FillProvider::send_transaction` works.

```rust
let sendable = provider.fill(request).await?;
match sendable {
    SendableTransaction::Transaction(transaction) => {
        provider.inner().submit_transaction(transaction).await?
    }
    SendableTransaction::Request(_) => {
        return Err(milon_provider::ProviderError::IncompleteTransaction.into());
    }
}
```

`with_wallet_filler` returns a new statically typed provider and leaves the original provider intact. Keep the original provider for queries and simulation, and derive a wallet-enabled provider as needed.

```rust
let read_provider = build_provider(rpc_url)?;
let write_provider = read_provider
    .with_wallet_filler(milon_client::WalletFiller::new(wallet));

let balance = read_provider.balance_of(token, account).await?;
let tx_hash = write_provider.transfer(token, recipient, amount).await?;
```

### 3.3 Voted Transactions

Mark requests for asynchronous on-chain multisig as voted and send them using this method.

```rust
let tx_hash = wallet_provider.send_voted_transaction(request).await?;
```

Leave the voted flag unset for ordinary transactions. See section 11 for constructing the vote intent.

## 4. Mnemonics and HD Wallets

```rust
use milon_local_wallet::{LocalWallet, Mnemonic, SignatureAlgorithm};

let mnemonic = Mnemonic::from_phrase(
    "alter twenty leader lock siege join rare radio debris helmet enable alcohol ecology evidence coconut ring vocal topple virus husband able field banner lake",
)?;

for account in 0..5 {
    let wallet = LocalWallet::from_mnemonic(
        &mnemonic,
        "",
        account,
        SignatureAlgorithm::FnDsa512,
    )?;
    println!("account {account}: {}", wallet.default_account());
}

let first = LocalWallet::from_mnemonic(&mnemonic, "", 0, SignatureAlgorithm::FnDsa512)?;
let same = LocalWallet::from_mnemonic(&mnemonic, "", 0, SignatureAlgorithm::FnDsa512)?;
assert_eq!(first.default_account(), same.default_account());

let protected = LocalWallet::from_mnemonic(
    &mnemonic,
    "TREZOR",
    0,
    SignatureAlgorithm::FnDsa512,
)?;
assert_ne!(first.default_account(), protected.default_account());
```

The same phrase, passphrase, account index, and algorithm produce the same address. Changing any of them changes the derivation. Generate a new mnemonic with `Mnemonic::generate_default()`, back it up securely, and keep it out of logs.

## 5. View Calls and Multicall

All view APIs come from `milon_provider::IdlProviderExt`. They issue `View` RPC requests without requiring a wallet.

### 5.1 Single View Calls

```rust
use milon_client::token;
use milon_provider::IdlProviderExt;

let result = provider
    .call(token::BalanceOf { token, account })
    .await?;
println!("balance: {result:?}");
```

A single `call` returns the method's declared output type. A server-side view failure returns a provider error.

### 5.2 tuple `multicall`

Use this for small sets of heterogeneous methods with a compile-time fixed count. The tuple preserves input order, and each element has its own `ViewResult`.

```rust
use milon_client::token;
use milon_provider::{IdlProviderExt, ViewResult};

let (balance, supply, metadata): (
    ViewResult<u64>,
    ViewResult<u64>,
    ViewResult<token::Metadata>,
) = provider
    .multicall((
        token::BalanceOf { token, account },
        token::TotalSupply { token },
        token::GetMetadata { token },
    ))
    .await?;

println!("balance={balance:?}, supply={supply:?}, metadata={metadata:?}");
```

### 5.3 `typed_multicall`

Use this to batch queries for the same view method. It returns `Vec<ViewResult<M::Output>>`.

```rust
let calls = vec![
    token::BalanceOf { token, account: account_a },
    token::BalanceOf { token, account: account_b },
    token::BalanceOf { token, account: account_c },
];
let results: Vec<ViewResult<u64>> = provider.typed_multicall(calls).await?;

for (account, result) in [account_a, account_b, account_c].into_iter().zip(results) {
    println!("{account}: {result:?}");
}
```

### 5.4 `dyn_multicall`

Use this when the method list is determined at runtime or when a request includes different output types. `DynMulticall` stores packed instructions in insertion order and returns `Vec<ViewResult<Token>>`.

```rust
use milon_idl_core::Token;
use milon_provider::{DynMulticall, IdlProviderExt, ViewResult};

let mut calls = DynMulticall::new();
calls.add(token::BalanceOf { token, account })?;
calls.add(token::TotalSupply { token })?;
calls.add(token::GetMetadata { token })?;

let results: Vec<ViewResult<Token>> = provider.dyn_multicall(calls).await?;
for result in results {
    match result {
        Ok(token) => println!("dynamic token: {token:?}"),
        Err(error) => eprintln!("one view failed: {error:?}"),
    }
}
```

Use `call` for single requests, tuple `multicall` for fixed heterogeneous requests, and `typed_multicall` to preserve the common Rust output type. `dyn_multicall` supports runtime composition and requires the caller to interpret each `Token` by its IDL discriminator and position.

## 6. Converting Tokens to Rust Structs with Tokenizable

`#[derive(Tokenizable)]` generates `into_token`, `from_token`, and `from_tokens` for a struct. Field names, field types, and nesting must match the IDL token.

```rust
use milon_idl_core::{Address, Detokenize, NamedToken, Token, Tokenizable as _};
use milon_idl_macro::Tokenizable;
use milon_primitives::AnySigner;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Tokenizable)]
struct Inner {
    address: Address,
    accounts: BTreeMap<u8, i16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Tokenizable)]
struct AccountProfile {
    address: Address,
    enabled: bool,
    display_name: String,
    any_signer: AnySigner,
    alias: Option<String>,
    revision: [u8; 4],
    roles: Vec<(u8, String)>,
    balances: BTreeMap<String, u64>,
    inner: Inner,
}

let profile = AccountProfile {
    address: Address::from_bytes(&[7; 20])?,
    enabled: true,
    display_name: "Milon validator".to_owned(),
    any_signer: AnySigner::new(Address::from_bytes(&[9; 20])?),
    alias: Some("validator-7".to_owned()),
    revision: [1, 0, 0, 7],
    roles: vec![(1, "operator".to_owned()), (2, "treasury".to_owned())],
    balances: BTreeMap::from([
        ("MIL".to_owned(), 1_000_000),
        ("USDM".to_owned(), 42_000),
    ]),
    inner: Inner {
        address: Address::from_bytes(&[8; 20])?,
        accounts: BTreeMap::from([(11, -11), (12, -12)]),
    },
};

let token = profile.clone().into_token();
let decoded = AccountProfile::from_token(token.clone())?;
assert_eq!(decoded, profile);
assert_eq!(AccountProfile::from_tokens(vec![token])?, profile);
```

To convert an item from dynamic multicall into a struct, match the result first and then call `from_token`.

```rust
let result = provider.dyn_multicall(calls).await?;
let profile = match result.into_iter().next() {
    Some(Ok(token)) => AccountProfile::from_token(token)?,
    Some(Err(error)) => return Err(format!("view failed: {error:?}").into()),
    None => return Err("missing view result".into()),
};
```

Missing fields, mismatched field types, and incorrect token structures return a detokenization error. Production code should use structured conversion results in place of a token's display text.

## 7. Decoding Transaction Receipts and Other Data

### 7.1 Fetching and Decoding Transaction History

After submitting a transaction, fetch its raw bytes by hash with `get_transaction_by_hash` and decode them with the official IDL registry in `milon_client`.

```rust
use milon_client::{decode_transaction_history, decode_transaction_response};
use milon_primitives::TxHash;

let raw = provider.get_transaction_by_hash(tx_hash).await?;
let history = decode_transaction_history(&raw)?;
println!("history: {history:#?}");
```

Each history returned by the node begins with a `0x00` format byte (`TxHistoryType::Base`).
The Postcard payload follows the format byte. Each history in a batch has its own prefix.
Pass the full response, including the prefix, to `decode_transaction_history`. The decoder rejects unknown formats and
supports `MSDK` frames. It cannot reliably identify unprefixed legacy Postcard history and does not attempt to infer that format.

Decode a simulation response as follows.

```rust
let raw = provider.simulate_transaction(transaction).await?;
let receipt = decode_transaction_response(&raw)?;
println!("receipt: {receipt:#?}");
```

### 7.2 Choosing a Decoder

| Input | Decoder | Result | Use |
| --- | --- | --- | --- |
| Packed instruction | `milon_client::decode_instruction` | `DecodedInstruction` | Inspect the application, method name, and arguments |
| Single resource | `milon_client::decode_resource(type_tag, bytes)` | `DecodedResource` | Decode a resource with a known type tag |
| Simulation response | `decode_transaction_response` | `SimulationReceipt<DecodedResource, DecodedEvent>` | Inspect execution results, access records, events, and resources |
| Transaction history | `decode_transaction_history` | `TxHistory<DecodedResource, DecodedEvent>` | Read the full history of an on-chain transaction |
| Transaction history without resource values | `decode_transaction_history_metadata` | `TxHistory<(), DecodedEvent>` | Inspect events and metadata while skipping resource decoding |
| View response | Automatic decoding by `call` or typed multicall | Declared output or `ViewResult` | Query application state |
| Dynamic view response | Automatic decoding by `dyn_multicall` | `ViewResult<Token>` | Run heterogeneous queries at runtime |

The following example decodes an instruction.

```rust
use milon_client::decode_instruction;

for instruction in transaction.instructions() {
    match decode_instruction(instruction) {
        Ok(decoded) => println!("{}: {:?}", decoded.instruction_name, decoded),
        Err(error) => eprintln!("unknown or malformed instruction: {error:?}"),
    }
}
```

Recognized app IDs dispatch to the corresponding official IDL decoder. Unknown app IDs, empty byte sequences, and incorrect type tags return errors. Decode history with a history decoder because its envelope contains the receipt, events, and resource lengths.

## 8. BLS12-381 Signature Aggregation and Verification

`BlsSignatureAggregator` combines BLS signatures over the same message. Verify the aggregate against that message and the aggregate of the corresponding BLS public keys.

```rust
use blst::min_pk::AggregatePublicKey;
use milon_crypto::{PublicKey, secretkey::SecretKey};
use milon_local_wallet::{BlsSignatureAggregator, LocalSigner, SignatureAlgorithm, Signer};

let message = b"aggregate local BLS signatures";
let signers = [1_u8, 2, 3]
    .into_iter()
    .map(|seed| {
        let secret = SecretKey::from_bytes(&[seed; 32])?;
        Ok::<_, Box<dyn std::error::Error>>(LocalSigner::from_secret_key(
            secret,
            SignatureAlgorithm::Bls12381,
        )?)
    })
    .collect::<Result<Vec<_>, _>>()?;

let mut aggregator = BlsSignatureAggregator::new();
for signer in &signers {
    aggregator.add_signature(&signer.sign_message(message)?)?;
}
let aggregate_signature = aggregator.build()?;

let public_keys = signers
    .iter()
    .map(|signer| signer.public_key().to_bls12381())
    .collect::<Result<Vec<_>, _>>()?;
let public_key_refs = public_keys.iter().collect::<Vec<_>>();
let aggregate_public_key = AggregatePublicKey::aggregate(&public_key_refs, true)?
    .to_public_key();

aggregate_signature.verify(message, &PublicKey::from(&aggregate_public_key))?;
println!("BLS aggregate signature verified");
```

The aggregate signature does not encode the signer count, signer order, or message. Store the participant or public key list separately. This verification method requires all signatures to cover the same message. In production, verify public key provenance and participant authorization, and use domain separation to prevent replay.

## 9. Common Token Provider Methods

Read-only Token methods use the shared `provider` directly. For writes, derive a provider with a `WalletFiller`. The following example shows common calls.

```rust
use milon_client::{TokenProviderExt, WalletFiller};

let read_provider = build_provider(rpc_url)?;
let token_provider = read_provider
    .with_wallet_filler(WalletFiller::new(wallet));

// Read operations
let metadata = read_provider.metadata(token).await?;
let balance = read_provider.balance_of(token, account).await?;
let frozen = read_provider.frozen_of(token, account).await?;
let allowance = read_provider.approval_of(token, owner, spender).await?;
let total_supply = read_provider.total_supply(token).await?;

// Write operations
let create_hash = token_provider.create_token(owner, metadata.clone()).await?;
let mint_hash = token_provider.mint(token, recipient, 1_000).await?;
let burn_hash = token_provider.burn(token, 100).await?;
let transfer_hash = token_provider.transfer(token, recipient, 100).await?;
let approve_hash = token_provider.approve(token, spender, 500).await?;
let revoke_hash = token_provider.revoke(token, spender).await?;
let transfer_from_hash = token_provider
    .transfer_from(token, owner, 100)
    .await?;
```

Other common methods include `mint_batch`, `transfer_batch`, `transfer_with_tag`, `freeze`, `unfreeze`, `set_icon`, compliance configuration, and `claim_faucet`. Signing depends on the wallet's default account and the request's signing plan. Check the authorization before calling, since the token owner, freezer, holder, and spender may be separate accounts.

For native MIL, use the corresponding `mil_*` methods.

```rust
let mil_balance = read_provider.mil_balance_of(account).await?;
let mil_supply = read_provider.mil_total_supply().await?;
let tx_hash = token_provider.mil_transfer(recipient, 10).await?;
```

## 10. Common Account Provider Methods

Account management calls also use a provider with a wallet filler. Voting methods are covered in the next section.

```rust
use milon_client::{AccountProviderExt, WalletFiller};

let read_provider = build_provider(rpc_url)?;
let account_provider = read_provider
    .with_wallet_filler(WalletFiller::new(account_wallet));

// Create and confirm an account
let faucet = account_provider.claim_faucet_with_cooldown_remaining().await?;
let create_hash = account_provider.create_account().await?;
let account = read_provider.account(owner).await?;

// Create a multisig account with public keys, corresponding weights, and a threshold
let create_multisig_hash = account_provider
    .create_multisig(public_keys, vec![1, 2, 3], 3)
    .await?;

// Manage signers
let add_hash = account_provider.add_signer(new_public_key, 1).await?;
let add_many_hash = account_provider
    .add_signers(new_public_keys, vec![1, 2], 2)
    .await?;
let remove_hash = account_provider.remove_signer(2, 3).await?;
let threshold_hash = account_provider.set_threshold(3).await?;
let weight_hash = account_provider.set_signer_weight(1, 2).await?;

let signer_info = read_provider.list_signers(owner).await?;
let resolved = read_provider.resolve_signers(owner).await?;
println!("account={account:?}, signers={signer_info:?}, resolved={resolved:?}");
```

The public key order in `create_multisig` determines the signer slot indices. `add_signer`, `remove_signer`, and `set_signer_weight` use on-chain slot indices. Before changing the threshold, ensure the new total weight still supports your recovery policy.

## 11. Asynchronous On-Chain Multisig and Voting

Use asynchronous on-chain multisig when signers run in separate processes and their private keys cannot be accessed together.

1. Pack the instructions and select the ones that require vote authorization using `VoteProposal.auth_bit`.
2. Compute `proposal_hash` using the node's chain ID, then submit the proposal with `vote_init(proposal)`.
3. Check the first-vote receipt for success. Save the owner, proposal hash, and first-vote transaction hash together.
4. Have each additional signer call `vote(proposal_hash)` with a wallet for their own slot. Poll `get_vote` and check that its `proposal_tx_hash` still identifies the same registration.
5. Submit the original packed instructions with `send_voted_transaction` and check the execution receipt.

```rust
use milon_client::{AccountProviderExt, WalletFiller, account::VoteProposal};
use milon_primitives::Bitmap64;
use milon_provider::Provider;

// The first-vote wallet is bound to the multisig owner and the first signer's slot.
let proposal = VoteProposal {
    instructions: vec![proposal_instruction.as_slice().to_vec()],
    auth_bit: Bitmap64::from_raw(1),
};
let proposal_hash = proposal.proposal_hash(provider.chain_id().await?);
let first_voter = provider.with_wallet_filler(WalletFiller::new(first_vote_wallet));
let proposal_tx_hash = first_voter.vote_init(proposal).await?;

let additional_voter = provider.with_wallet_filler(WalletFiller::new(vote_wallet));
additional_voter.vote(proposal_hash).await?;
let (meta, signer_bitmap, ready) = provider.get_vote(owner, proposal_hash).await?;
```

Each voting wallet needs the `MultisigSlot` for its own signer. The `ready` flag reports whether the accumulated vote weight meets the threshold. The relayer can pay for execution with a wallet that has the vote owner registered as a multisig account.

```rust
use milon_primitives::{AccountAuthorization, SigningPlan};
use milon_provider::TransactionRequest;

let relayer_provider = provider.with_wallet_filler(WalletFiller::new(relayer_wallet));
let plan = SigningPlan::new(relayer)
    .authorize(AccountAuthorization::new(owner, vec![0]))
    .authorize(AccountAuthorization::new(relayer, Vec::new()).with_payer());
let request = TransactionRequest::new(vec![proposal_instruction])?
    .with_payer(relayer)
    .with_signing_plan(plan);
let execution_tx_hash = relayer_provider.send_voted_transaction(request).await?;
```

Look up the successful execution receipt by `execution_tx_hash` and match the Account App's `VoteExecuted` event by owner, proposal hash, and first-vote transaction hash. One first-vote transaction can contain several proposals. Registering the same content again can reuse the proposal hash while creating a different `proposal_tx_hash`. Use `get_vote_proposal` to recover the original instructions for the current registration.

Rebuild and re-sign any pending first-vote transaction constructed with the previous `VoteInit` layout.

## 12. Error Handling and Checklist

- Invalid URLs, RPC timeouts, unavailable nodes, and HTTP 429 or 5xx responses surface as transport or provider errors. The reliable transport retries transient errors. Check the transaction's status by hash after submission.
- If a `TransactionRequest` lacks the chain ID, stamp, payer, or signing plan, check that the recommended fillers and the appropriate terminal filler are enabled.
- If `fill` returns `SendableTransaction::Request`, signing is incomplete. Simulation and submission require a final transaction.
- Provide a signed, stamped transaction to `submit_transaction`.
- Each multicall item records its own failure in its `ViewResult`. Inspect individual results even if the RPC succeeds.
- A `Tokenizable::from_token` failure usually means that a field name or type differs from the IDL.
- Receipt and history decoding require the correct official IDL type tags. Treat unknown applications, unknown type tags, and truncated bytes as input errors.
- If multisig fails, check the owner, slot index, weight, threshold, authorized instruction indices, and payer in that order.

In production, keep request construction, filling and signing, simulation, submission, and lookup and decoding by hash in separate functions so retries do not accidentally run the signing flow again.


## Chain Upgrade for Post-Quantum Authorization and Simulation Responses

Classical-key accounts (Ed25519, Secp256k1, and BLS) cannot be extended into multisig accounts.
`create_multisig` requires FN-DSA authorization from the owner and FN-DSA public keys for all initial members.
Existing post-quantum accounts can delegate ordinary transactions to classical keys. Account management still requires
current FN-DSA signatures meeting the chain's required weight. Classical signatures and historical vote weight cannot satisfy that requirement.

`decode_transaction_response` now returns `SimulationReceipt<DecodedResource, DecodedEvent>`.
Existing fields such as `error`, `access`, `events`, and `gas_charged` remain directly accessible. The response adds `signers`.

```rust,ignore
let response = milon_client::decode_transaction_response(&raw_response)?;
for requirement in &response.signers {
    println!("{} requires_pq_signature={}",
        requirement.address, requirement.requires_pq_signature);
}
```

Simulation can collect signer requirements before signatures are available. Supply the chain ID, timestamp, instructions, and
other required fields. Use `requires_pq_signature` to choose the appropriate FN-DSA key before signing and submitting.
The SDK leaves key selection and re-signing to the caller. Older nodes return no signer metadata, so the decoded `signers` field is empty.
An empty list indicates missing metadata and leaves post-quantum signature requirements undetermined.

The current simulation wire format is `MSDK` version 2. The SDK also accepts version 1 and legacy responses.
Persisted history receipts use `Receipt` and omit fields specific to simulation.
`milon_client::idls::app_err::get_app_err(69)` returns `PqSignatureRequired`.
The current validator error takes precedence over the legacy randomness application error with the same code.

## Gas Payment and Hongbao

Hongbao uses App ID 8. Rebuild pending Hongbao instructions with the updated bindings before signing. Account signer identities now support Secp256k1, Ed25519, BLS12-381, and FN-DSA-512. `SignerIdentity::public_key()` returns a `PublicKey` directly.

A chargeable instruction uses its instruction payer first, then the default transaction payer, then the application sponsor when supported. An account other than the default payer claims gas by setting bit 63 and the business instruction bits for the instructions it pays. A separate default payer sets only bit 63. Set the payer and instruction order before signing because both are part of the transaction hash.

Use `SigningPlan::new(default_payer)` to configure a default payer or `SigningPlan::without_default_payer()` to use instruction payers or application sponsorship. `SigningPlan::payer()` returns an `Option<Address>`. The wallet filler uses the typed method's declared business signers and payment policy. For a role resolved from chain state, it uses the wallet's default account unless you supply a signing plan. A sponsored method such as `hongbao::ClaimHongbao` uses the application sponsor for a single-signature account by default. For a multisig account the wallet filler assigns gas to the business signer before signing. Hongbao and Social claims use `AnySigner`, so a self-paying multisig claimant can sign with one current member. Application sponsorship accepts at most one business account with one current signature. Use an explicit payment plan or `TransactionRequest::with_payer` when a method needs signatures from multiple accounts.

Vote authorization requires explicit payment. When the voted multisig account pays gas itself, include current member signatures that meet its payment threshold. When a separate account pays, the vote-gated account can omit its current signatures.

## Social Community DIDs

Community methods now take `community_did: Address`. After submitting `CreateCommunity`, find the `CommunitySettings` write in its successful receipt and call `get_resource_path_by_hash` with the write's resource hash. The path contains the DID address. `HongbaoCommunity` returns the community DID as an `Address`.

`CreateCommunity` and `UpdateCommunityUri` accept either a public HTTP, HTTPS or IPFS URI or inline JSON. The limit is 512 UTF-8 bytes. Use `CommunityMembership` to check membership. The chain issues a public `CommunityMember` credential for each member.

A direct invitation uses `AddCommunityMember`. The administrator and invitee both authorize the instruction, and the administrator pays for the invitation instruction.

```rust
use milon_client::{idl_core::Method, social};
use milon_primitives::{AccountAuthorization, Signer, SigningPlan};
use milon_provider::TransactionRequest;

let invitation = social::AddCommunityMember {
    admin: Signer::new(admin),
    community_did,
    member: Signer::new(invitee),
}.pack()?;
let plan = SigningPlan::new(admin)
    .authorize(AccountAuthorization::new(admin, vec![0]).with_payer())
    .authorize(AccountAuthorization::new(invitee, vec![0]));
let request = TransactionRequest::new(vec![invitation])?
    .with_payer(admin)
    .with_signing_plan(plan);
```

Use `RemoveCommunityMembers { admin, community_did, members }` with 1–64 distinct member addresses. Pass a one-element vector for a single removal. Dissolution requires the owner to be the last member. Rebuild and re-sign pending community transactions created with the numeric-ID bindings.

For `FollowSponsored`, use a transaction with no explicit payer to charge the sponsor pool. A user who unfollows can follow again through the same sponsored instruction.

## Bridge withdrawal reservations

On bridge-enabled nodes, use the supplemental `milon_client::bridge` bindings for App 14. After the request reaches Milon finality, query `GetWithdrawal` by withdrawal ID or `GetWithdrawalByNonce` by holder and client nonce. The returned order includes `fee_sequence`. Match a nonzero fee to the Funds debit within the same transaction. Zero-fee orders have no sequence.

New requests do not emit `WithdrawalReserved`. Consumers that discover orders from transaction histories should look for the first committed write of the withdrawal reservation. A successful retry can reuse an existing order. Check EVM payment and Milon settlement separately.
