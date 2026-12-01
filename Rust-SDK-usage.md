# Milon Rust SDK 使用指南

本文面向使用 Rust 访问 Milon RPC、构造和签名交易、执行 view 查询以及调用 Token/Account 应用的开发者。文中的代码直接使用 SDK 公共 API；RPC 地址、账户和 Token 地址请替换为你的网络配置。

> **安全提示**：私钥、助记词和签名结果只应保存在受保护的运行环境中。文中的固定 seed、示例助记词和地址仅用于演示，不能用于生产资产。

## 1. 依赖与统一 Provider

### 1.1 依赖

应用至少需要以下 crate。若应用位于同一个 Cargo workspace，可使用 workspace dependency；发布到 registry 时使用对应版本号。

```toml
[dependencies]
milon-client = "1"
milon-crypto = "1"
milon-idl-core = "1"
milon-idl-macro = "1"
milon-local-wallet = "1"
milon-primitives = "1"
milon-provider = "1"
milon-rpc-client = "1"
milon-transport = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }
url = "2"
```

### 1.2 推荐的统一构造方式

后文默认使用下面的 `build_provider`。它构造的是没有 terminal wallet filler 的查询/请求 provider：

```rust
use milon_client::reliable_transport;
use milon_provider::{FillProvider, NoTerminal, ProviderBuilder, RecommendedFillers, RootProvider};
use milon_rpc_client::RpcClient;
use milon_transport::http::HttpInvokeTransport;
use std::{error::Error, time::Duration};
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
    let provider = build_provider("http://47.84.39.153:6280/milon/v1")?;
    let _chain_id = provider.chain_id().await?;
    println!("provider is ready");
    Ok(())
}
```

`ProviderBuilder::new()` 默认启用 `ChainIdFiller` 和 `StampFiller`。它们只在填充 `TransactionRequest` 时使用，不会改变 view call。`ProviderBuilder::default()` 是空 filler；需要时可调用 `.with_recommended_fillers()` 重新启用，或用 `.disable_recommended_fillers()` 关闭推荐 filler。

### 1.3 timeout 与 retry

`milon_client::reliable_transport` 是 SDK 提供的推荐封装：

- 每次 RPC 请求的总时间上限为 10 秒，包含重试过程中各次调用；超时会转换为 `TransportError::Timeout`。
- 默认允许 5 次额外重试，因此最多发起 6 次请求。
- 使用指数退避。
- 会重试连接不可用、传输超时、HTTP 408、429 和 5xx。
- 不会重试线缆编码/解码错误、应用自定义错误以及其他确定性错误。

```rust
let transport = HttpInvokeTransport::new(Url::parse(rpc_url)?);
let client = RpcClient::builder()
    .transport(reliable_transport(transport), false);
let provider = ProviderBuilder::new().connect_client(client);
```

`reliable_transport` 的默认 timeout 和 retry 次数是固定策略：`RPC_REQUEST_TIMEOUT` 为 10 秒，`DEFAULT_RETRY_TIMES` 为 5。如果需要改变重试次数，可以使用 `milon_client::ClientRetryPolicy::new(n)` 作为 Tower retry policy 自行组合 transport；timeout 仍应包住整个 retry service，以便限制整个 RPC 操作，而不是只限制单次尝试。无论是否自定义，都不要对已经明确失败的交易盲目重试：查询通常安全，提交交易应结合交易幂等性和 hash 查询确认结果。

后文所有 provider 代码都从 `build_provider` 获得 `provider`；不会重新创建另一种 RPC 连接。

### 1.4 使用 gRPC RPC

gRPC 和 HTTP RPC 的区别只在 transport 的构建方式，二者都会把请求交给同一套 `RpcClient` 和 `Provider`。gRPC 使用 postcard-over-gRPC 的 unary RPC，通常连接 `50051` 端口；HTTP RPC 使用 `HttpInvokeTransport` 发送 HTTP 请求，通常连接 `/milon/v1` endpoint。

使用 gRPC 时，需要为两个 crate 启用 `grpc` feature：

```toml
[dependencies]
milon-client = { version = "1", features = ["grpc"] }
milon-transport = { version = "1", features = ["grpc"] }
```

下面是一个完整的 gRPC 使用示例。健康检查是可选的；它适合在应用启动时确认节点的版本化 gRPC RPC 服务已经处于 serving 状态。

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

    // 只有 transport 的构建方式不同；RpcClient 和 Provider API 与 HTTP RPC 相同。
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

启用 TLS 时，将 endpoint 改为 `https://`，并可通过以下环境变量提供 CA 证书和 TLS 服务域名：

```text
MILON_GRPC_URL=https://node.example.com:50051
MILON_GRPC_CA_FILE=/path/to/ca.pem
MILON_GRPC_TLS_DOMAIN=node.example.com
```

gRPC 与 HTTP RPC 的构建对比如下：

| 项目 | HTTP RPC | gRPC RPC |
| --- | --- | --- |
| transport | `HttpInvokeTransport::new(Url::parse(rpc_url)?)` | `GrpcInvokeTransport::connect(GrpcTransportConfig::new(endpoint)).await?` |
| 可靠传输封装 | `reliable_transport(transport)` | `reliable_grpc_transport(transport)` |
| `RpcClient` 构建 | `RpcClient::builder().transport(..., false)` | 完全相同 |
| `Provider` 构建 | `ProviderBuilder::new().connect_client(client)` | 完全相同 |
| 上层调用 | `provider.get_chain_head()`、`call`、`multicall`、交易发送等 | 完全相同 |
| 连接建立 | `HttpInvokeTransport::new` 同步创建 | `GrpcInvokeTransport::connect` 异步建立连接 |

因此，切换 gRPC 不需要修改上层 provider 或业务代码。只需替换 transport、对应的可靠传输封装，并在 gRPC 连接初始化处使用 `.await`；provider 创建完成后，查询、simulate、fill、签名和交易发送的用法与 HTTP RPC 没有区别。建议把两种 transport 的构建封装在不同的 `build_provider` 函数中，让后续业务代码只依赖统一的 provider 类型和 trait。

## 2. LocalWallet 与签名

### 2.1 单签

`LocalWallet::new` 接受一个 `LocalSigner`，该 signer 的地址成为默认账户。SDK 支持 `Ed25519`、`Secp256k1`、`Bls12381` 和 `FnDsa512`；通过 `LocalSigner::from_secret_key` 或 `LocalSigner::random` 创建 signer。

```rust
use milon_crypto::secretkey::SecretKey;
use milon_local_wallet::{LocalSigner, LocalWallet, SignatureAlgorithm};

let secret_key = SecretKey::new_pure();
let signer = LocalSigner::from_secret_key(secret_key, SignatureAlgorithm::Ed25519)?;
let wallet = LocalWallet::new(signer);

println!("default account: {}", wallet.default_account());
println!("public key: {}", wallet.default_public_key()?.to_bs58());
```

对一个已经有 `chain_id`、`stamp`、payer 和 instruction 的 `Transaction`，单签可以直接调用：

```rust
let mut transaction = Transaction::new_with_stamp(
    chain_id,
    stamp,
    Some(wallet.default_account()),
    instructions,
);
wallet.sign_transaction(&mut transaction)?;
```

`sign_transaction` 会为所有 instruction 建立默认授权，并把默认账户作为 payer。需要精确控制每个 instruction 的授权时，使用 `SigningPlan`。

### 2.2 SigningPlan 与多签

`AccountAuthorization` 把一个账户和它要签名的 instruction 下标绑定起来；下标从 0 开始。`SigningPlan::new(payer)` 指定交易 payer，随后用 `.authorize(...)` 加入授权。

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

上例中的 `account_snapshots` 是链上账户 signer/weight/threshold 的解析结果；如果钱包只包含普通单签账户，也可以直接用 `wallet.sign_transaction`。使用 FillProvider 时，`WalletFiller` 会负责把 `SigningPlan` 和链上账户解析连接起来。

链下多签账户可以通过 `MultisigSlot` 创建：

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

threshold 是需要达到的权重总和。创建后，钱包按账户的 signer slot 生成对应的多签信息；不要把“有多个私钥”误认为“任意多个签名都有效”，最终是否通过由链上账户的 slot、weight 和 threshold 决定。

### 2.3 多个 IX 交叉签名

一个交易可以包含多个 instruction，并让不同账户分别负责不同的 IX。下面的构造方式适合转账、应用初始化和批量操作混在一个交易中的场景：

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

这里的关键是 `SigningPlan` 使用真实 IX 下标，钱包注册的 signer 必须覆盖授权 owner。`FillProvider::fill` 会先补 chain id 和 stamp，再由 `WalletFiller` 根据 plan 完成签名。

```rust
let provider = build_provider(rpc_url)?;
let (request, wallet) = build_cross_signed_request()?;
let wallet_provider = provider.with_wallet_filler(milon_client::WalletFiller::new(wallet));
let sendable = wallet_provider.fill(request).await?;
```

### 2.4 手工构造 Transaction 并签名

不使用 terminal filler 时，开发者可以完全控制 transaction 的字段和签名顺序：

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

这个流程适合硬件钱包、远程签名服务或需要序列化最终交易后再传输的场景。

## 3. simulate、fill 与发送

### 3.1 simulate_transaction

`simulate_transaction` 接受最终 `Transaction`，返回原始 RPC response。它不会自动执行 `ChainIdFiller`、`StampFiller` 或 `WalletFiller`，因此调用前需要自行准备字段；下面演示模拟已签名交易：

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

通常应在 simulate 成功后再发送同一个已经填充的 transaction：

```rust
let tx_hash = provider.submit_transaction(transaction).await?;
```

如果重新把原始 request 传给 `send_transaction`，它会重新填充并重新签名，stamp 或签名结果可能不同。

### 3.2 `submit_transaction` 与 `send_transaction` 的区别

这是 SDK 中最重要的边界：

| 项目 | `Provider::submit_transaction` | `FillProvider::send_transaction` |
| --- | --- | --- |
| 输入 | 最终的 `Transaction` | 未完成的 `TransactionRequest` |
| chain id/stamp | 调用者必须准备好 | 由普通 filler 补全 |
| payer/signing plan | 调用者必须准备好 | request 可携带，wallet filler 可解析默认值 |
| 签名 | 不签名、不修改 | terminal filler（通常 `WalletFiller`）负责签名 |
| simulate 后复用 | 直接提交同一个最终 transaction | 传 request 会重新执行填充流水线 |
| 适合场景 | 手工签名、硬件钱包、离线签名、重放同一最终字节 | 在线钱包、业务方法直接发起写交易 |
| 失败边界 | 交易不完整时在提交入口失败 | 没有 terminal filler 时返回 `IncompleteTransaction` |

`FillProvider::send_transaction` 的内部逻辑等价于：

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

`with_wallet_filler` 返回一个新的静态 provider 类型，不会修改原 provider。建议保留无钱包 provider 用于查询和 simulate，再按需派生 wallet provider：

```rust
let read_provider = build_provider(rpc_url)?;
let write_provider = read_provider
    .with_wallet_filler(milon_client::WalletFiller::new(wallet));

let balance = read_provider.balance_of(token, account).await?;
let tx_hash = write_provider.transfer(token, recipient, amount).await?;
```

### 3.3 vote 交易

链上异步多签交易必须把 request 标记为 voted，并使用：

```rust
let tx_hash = wallet_provider.send_voted_transaction(request).await?;
```

普通交易不要设置 voted 标记；vote intent 的构造见第 9 节。

## 4. 助记词与 HD wallet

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

相同 phrase、passphrase、account index 和算法会得到确定性地址；修改任一项都会改变派生结果。`Mnemonic::generate_default()` 可生成新助记词，生成后应立即以安全方式备份，不能写入日志。

## 5. View call 与 multicall

所有 view API 都来自 `milon_provider::IdlProviderExt`。它们只发起 `View` RPC，不需要钱包。

### 5.1 单个 view call

```rust
use milon_client::token;
use milon_provider::IdlProviderExt;

let result = provider
    .call(token::BalanceOf { token, account })
    .await?;
println!("balance: {result:?}");
```

单个 `call` 直接返回该方法声明的 output 类型。若服务端返回 view failure，调用会返回 provider error。

### 5.2 tuple `multicall`

适合少量、异构且数量在编译期确定的方法。返回值是按输入顺序排列的 tuple，每个元素都保留自己的 `ViewResult`：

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

适合同一种 view method 的批量查询，返回 `Vec<ViewResult<M::Output>>`：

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

适合运行时决定方法列表，或一次请求中包含不同 output 类型。`DynMulticall` 按加入顺序保存 packed instruction，返回 `Vec<ViewResult<Token>>`：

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

三种方式的选择：单个 `call` 最简单；tuple `multicall` 最适合固定的异构调用；`typed_multicall` 保留同类 output 的 Rust 类型；`dyn_multicall` 最灵活，但调用者需要根据 IDL discriminator 和业务顺序解释 `Token`。

## 6. Tokenizable：把 Token 转成 Rust 结构体

`#[derive(Tokenizable)]` 会为结构体生成 `into_token`、`from_token` 和 `from_tokens`。字段名、字段类型和嵌套结构必须与 IDL Token 一致。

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

将动态 multicall 的某一项转换为结构体时，先匹配结果，再调用 `from_token`：

```rust
let result = provider.dyn_multicall(calls).await?;
let profile = match result.into_iter().next() {
    Some(Ok(token)) => AccountProfile::from_token(token)?,
    Some(Err(error)) => return Err(format!("view failed: {error:?}").into()),
    None => return Err("missing view result".into()),
};
```

字段缺失、字段类型不一致或错误的 Token 结构不会 panic，而是返回 detokenize error。生产代码不要只依赖 Token 的显示文本，应依赖结构化转换结果。

## 7. Transaction receipt 与各类型 decode

### 7.1 获取并解码交易历史

提交 hash 后，先通过 `get_transaction_by_hash` 获取原始 bytes，再让 `milon_client` 的官方 IDL registry 解码：

```rust
use milon_client::{decode_transaction_history, decode_transaction_response};
use milon_primitives::TxHash;

let raw = provider.get_transaction_by_hash(tx_hash).await?;
let history = decode_transaction_history(&raw)?;
println!("history: {history:#?}");
```

节点返回的交易历史包含 `0x00` 格式字节（`TxHistoryType::Base`），后面才是
Postcard 正文；批量响应中的每笔历史也各自包含格式字节。直接把完整返回值交给
`decode_transaction_history`，不要手动去掉前缀。解码器拒绝未知格式，继续支持
`MSDK` framed 格式；不自动猜测没有格式字节的旧 Postcard 历史，因为两者无法可靠区分。

simulation response 使用：

```rust
let raw = provider.simulate_transaction(transaction).await?;
let receipt = decode_transaction_response(&raw)?;
println!("receipt: {receipt:#?}");
```

### 7.2 各层数据应该用什么 decode

| 原始数据 | 解码方法 | 结果 | 用途 |
| --- | --- | --- | --- |
| packed instruction | `milon_client::decode_instruction` | `DecodedInstruction` | 打印应用、方法名和参数 |
| 单个 resource | `milon_client::decode_resource(type_tag, bytes)` | `DecodedResource` | 已知道资源 type tag 时解码 |
| simulate response | `decode_transaction_response` | `SimulationReceipt<DecodedResource, DecodedEvent>` | 检查执行结果、访问记录、事件和资源 |
| transaction history | `decode_transaction_history` | `TxHistory<DecodedResource, DecodedEvent>` | 读取已落链交易完整历史 |
| history 但不需要资源值 | `decode_transaction_history_metadata` | `TxHistory<(), DecodedEvent>` | 只关心事件和元数据，减少资源解码 |
| view response | `call`/typed multicall 自动 decode | 声明的 output 或 `ViewResult` | 查询应用状态 |
| dynamic view response | `dyn_multicall` 自动 decode | `ViewResult<Token>` | 运行时异构查询 |

解码 instruction 的例子：

```rust
use milon_client::decode_instruction;

for instruction in transaction.instructions() {
    match decode_instruction(instruction) {
        Ok(decoded) => println!("{}: {:?}", decoded.instruction_name, decoded),
        Err(error) => eprintln!("unknown or malformed instruction: {error:?}"),
    }
}
```

官方 IDL 支持的 app id 会自动分派到对应 decoder；未知 app id、空 bytes 或错误 type tag 会返回错误。不要把 history bytes 当作单个 resource 直接反序列化，history 外层还包含 receipt、事件和资源长度信息。

## 8. BLS12-381 聚合签名与验签

`BlsSignatureAggregator` 聚合的是同一条 message 的 BLS 签名。验签时必须同时聚合对应的 BLS public key，并使用同一 message：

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

签名者数量、签名顺序和 message 不需要写入聚合签名本身，因此业务层必须另外保存参与者列表或其公钥列表。不同 message 的签名不能直接这样聚合后验签；生产环境还应验证公钥来源、参与者权限和防重放域分离。

## 9. Token Provider 常用方法

Token 扩展分为只读和写入两类。只读方法可直接使用统一的 `provider`；写入方法先从它派生带 `WalletFiller` 的 provider。下面的片段展示常见 API：

```rust
use milon_client::{TokenProviderExt, WalletFiller};

let read_provider = build_provider(rpc_url)?;
let token_provider = read_provider
    .with_wallet_filler(WalletFiller::new(wallet));

// 查询
let metadata = read_provider.metadata(token).await?;
let balance = read_provider.balance_of(token, account).await?;
let frozen = read_provider.frozen_of(token, account).await?;
let allowance = read_provider.approval_of(token, owner, spender).await?;
let total_supply = read_provider.total_supply(token).await?;

// 写入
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

其他常用方法包括 `mint_batch`、`transfer_batch`、`transfer_with_tag`、`freeze`、`unfreeze`、`set_icon`、compliance 配置以及 `claim_faucet`。写入调用的签名账户取决于 wallet 默认账户和 request 的 signing plan；Token owner、freezer、holder 和 spender 不一定是同一个账户，调用前要确认授权关系。

原生 MIL 使用对应的 `mil_*` 方法，例如：

```rust
let mil_balance = read_provider.mil_balance_of(account).await?;
let mil_supply = read_provider.mil_total_supply().await?;
let tx_hash = token_provider.mil_transfer(recipient, 10).await?;
```

## 10. Account Provider 常用方法（不含 vote）

Account 的普通管理调用同样通过带 wallet filler 的 provider：

```rust
use milon_client::{AccountProviderExt, WalletFiller};

let read_provider = build_provider(rpc_url)?;
let account_provider = read_provider
    .with_wallet_filler(WalletFiller::new(account_wallet));

// 创建与确认账户
let faucet = account_provider.claim_faucet_with_cooldown_remaining().await?;
let create_hash = account_provider.create_account().await?;
let account = read_provider.account(owner).await?;

// 创建多签账户：公钥、对应权重、threshold
let create_multisig_hash = account_provider
    .create_multisig(public_keys, vec![1, 2, 3], 3)
    .await?;

// signer 管理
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

`create_multisig` 的公钥顺序决定 signer slot 的 index；`add_signer`、`remove_signer` 和 `set_signer_weight` 使用 slot index，不是公钥在本地数组中的临时位置。修改 threshold 前应确认新的总权重仍能满足业务恢复策略。

## 11. 链上异步多签与 vote

链上异步多签适用于 signer 不在同一进程、不能同时拿到所有私钥的情况。流程是：

1. 生成唯一的 proposal instruction 和 intent hash。
2. owner 或 relayer 以 `vote_init` 创建链上 vote。
3. 每个 signer 使用只包含自己 slot 的 `LocalWallet` 调用 `vote`。
4. 查询 `get_vote`，直到 `ready == true`。
5. relayer 使用原 proposal、payer 和 signing plan 调 `send_voted_transaction`。

下面展示核心代码。proposal 必须在所有 signer 之间完全一致，不能每次重新构造出不同 stamp 或不同 instruction。

```rust
use milon_client::{AccountProviderExt, WalletFiller, account::VoteProposal};
use milon_crypto::{hash32_hasher, Address};
use milon_idl_core::{Method, WriteMethod};
use milon_local_wallet::{LocalWallet, MultisigSlot};
use milon_primitives::{AccountAuthorization, B256, ChainId, SigningPlan, TransactionRequest};
use milon_provider::Provider;

fn intent_hash(proposal: &milon_primitives::PackedInstruction) -> B256 {
    let instruction_hash = proposal.ix_hash(ChainId::new(900_000_001));
    let mut hasher = hash32_hasher(b"milon.ix-auth.batch.v1");
    hasher.update(instruction_hash.as_ref());
    hasher.update(instruction_hash.as_ref());
    B256::new(*hasher.finalize().as_bytes())
}

async fn initialize_vote(
    provider: &impl AccountProviderExt,
    owner: Address,
    proposal: VoteProposal,
    wallet: LocalWallet,
) -> Result<(), Box<dyn std::error::Error>> {
    let signed_provider = provider.with_wallet_filler(WalletFiller::new(wallet));
    signed_provider
        .vote_init(proposal.intent_hash, proposal.proposal.clone())
        .await?;
    println!("vote initialized for {owner}: {}", proposal.intent_hash);
    Ok(())
}

async fn cast_vote(
    provider: &impl AccountProviderExt,
    owner: Address,
    intent: B256,
    wallet: LocalWallet,
) -> Result<bool, Box<dyn std::error::Error>> {
    let signed_provider = provider.with_wallet_filler(WalletFiller::new(wallet));
    signed_provider.vote(intent).await?;
    Ok(signed_provider.get_vote(owner, intent).await?.2)
}
```

实际构造 `VoteProposal` 时，应把同一个 packed proposal 和它的 intent hash 交给所有参与方。每个投票钱包只需要本地 signer 对应的 `MultisigSlot`：

```rust
let vote_wallet = LocalWallet::new_multisig(
    owner,
    vec![MultisigSlot::with_weight(slot_index, slot_weight, slot_signer)],
    slot_weight,
)?;

let ready = cast_vote(&provider, owner, intent_hash, vote_wallet).await?;
```

当 vote info 的 ready 字段变为 true 后，由 relayer 提交原 proposal。relayer 可以是 payer signer，而不是多签账户的每个投票 signer：

```rust
let relayer_wallet = LocalWallet::new(relayer_signer);
let relayer_provider = provider
    .with_wallet_filler(WalletFiller::new(relayer_wallet));

let request = TransactionRequest::new(vec![proposal_instruction])?
    .with_payer(relayer)
    .with_signing_plan(
        SigningPlan::new(relayer)
            .authorize(AccountAuthorization::new(relayer, vec![0]).with_payer()),
    );

let tx_hash = relayer_provider.send_voted_transaction(request).await?;
println!("voted transaction: {tx_hash}");
```

链下多签是在一次 `LocalWallet::sign_transaction` 中收集所有签名；链上异步多签则把签名收集过程拆成多个链上 vote 交易，最终由 relayer 发送带 voted 标记的 proposal。两者不能混用：已经完成链上 vote 的 proposal 应保持 instruction bytes 和 intent hash 不变。

## 12. 错误处理与检查清单

- URL 解析错误、RPC timeout、不可用节点和 HTTP 429/5xx 属于 transport/provider 层错误；可由可靠 transport 重试，但提交后应查询 hash 确认状态。
- `TransactionRequest` 缺少 chain id、stamp、payer 或签名计划时，先检查是否启用了推荐 filler 和正确 terminal filler。
- `fill` 返回 `SendableTransaction::Request` 表示还没有最终签名；不能把它传给只接受最终 transaction 的 simulate 或 submit 入口。
- `submit_transaction` 不会替你签名，也不会自动补 stamp。
- multicall 的单项失败保存在对应 `ViewResult` 中；不要因为整个 RPC 成功就假设每个结果都成功。
- `Tokenizable::from_token` 失败通常表示字段名或字段类型与 IDL 不一致。
- receipt/history decode 需要正确的官方 IDL type tag；未知 app、type tag 或截断 bytes 应作为输入错误处理。
- 多签失败时依次检查 owner、slot index、weight、threshold、授权 IX 下标和 payer 是否一致。

建议在生产应用中把“构造 request”“填充/签名”“simulate”“submit”“按 hash 查询并 decode”分成独立函数，以便重试时不会误把一次签名流程执行多次。


## 链升级：抗量子授权与模拟响应

普通密钥账户（Ed25519、Secp256k1、BLS）不能扩展为多签账户。
`create_multisig` 要求 owner 使用 FN-DSA 授权，且初始成员全部为 FN-DSA 公钥。
已有抗量子账户可以委托普通密钥参与普通交易；账户管理操作仍需要当前 FN-DSA
签名达到链要求的权重，普通签名及历史 vote 权重不能替代这些签名。

`decode_transaction_response` 现在返回 `SimulationReceipt<DecodedResource, DecodedEvent>`。
原有的 `error`、`access`、`events`、`gas_charged` 等字段保持直接访问，新增 `signers`：

```rust,ignore
let response = milon_client::decode_transaction_response(&raw_response)?;
for requirement in &response.signers {
    println!("{} requires_pq_signature={}",
        requirement.address, requirement.requires_pq_signature);
}
```

模拟可在没有实际签名时收集 signer 要求；仍需提供交易的链 ID、时间戳、指令及其他
必要字段。客户端应根据 `requires_pq_signature` 选择 FN-DSA 密钥，再签名和提交。
SDK 不会根据模拟结果自动更换密钥或重签交易。旧节点响应解码后的 `signers` 为空，
表示没有返回元数据，不能据此判定交易不需要抗量子签名。

新版模拟 wire 为 `MSDK` version 2；SDK 同时支持旧版 version 1 和 legacy 响应。
持久化历史收据保持 `Receipt` 类型，不包含模拟专用字段。
`milon_client::idls::app_err::get_app_err(69)` 返回 `PqSignatureRequired`，
当前 validator 错误码优先于历史 randomness 应用的同号错误。

IDL 同步还包含 staking/validator 职责调整、token/social 的 Gift → Hongbao
命名变更，以及 keyless 的统一 Authenticate/Bind 接口；调用已移除的旧类型需按新 IDL 迁移。
