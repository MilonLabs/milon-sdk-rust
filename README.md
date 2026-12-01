# milon-sdk-rust

See the [Milon Rust SDK usage guide](Rust-SDK-usage.md).

Milon Rust SDK workspace provides the client-side building blocks for working
with a Milon node from Rust. It contains wire primitives, IDL code generation,
RPC transport/client layers, a provider facade, and a local wallet for signing
transactions.

The workspace crates are marked `publish = false`. Cargo fetches `milon_wallet`
and `milon_crypto` from [MilonLabs/milon-crates](https://github.com/MilonLabs/milon-crates)
at tag `v0.1.0`.

## Crates

| Crate | Package | Purpose |
| --- | --- | --- |
| `primitives` | `milon_primitives` | Chain wire primitives such as transactions, packed instructions, chain IDs, hashes, blocks, receipts, events, and signer types. |
| `idl-core` | `milon_idl_core` | Runtime IDL model, instruction/event decoding, tokens, typed method traits, and global decoder registry. |
| `idl-macro` | `milon_idl_macro` | `idl!` procedural macro for generating typed Rust instruction and event bindings from Milon IDL JSON files. |
| `types` | `milon_rpc_types` | RPC encoding/decoding traits, JSON-RPC facade types, invoke envelopes, and wire-friendly value wrappers. |
| `transport` | `milon_transport` | Tower-compatible invoke transport abstraction and HTTP transport implementation. |
| `rpc-client` | `milon_rpc_client` | Lazy RPC facade client built on top of a transport service. |
| `provider` | `milon_provider` | Higher-level provider API for chain queries, transaction submission, IDL calls, and wallet integration. |
| `local-wallet` | `milon_local_wallet` | Local private-key wallet, signer registry, signing plans, account authorization, mnemonic and derivation helpers. |

## Requirements

- Rust toolchain: `nightly-2026-05-26` from `rust-toolchain.toml`.
- Rust edition: 2024.
- Minimum Rust version declared by the workspace: `1.89.0`.
- Access to the MilonLabs Git repository listed above when fetching dependencies.
- A sibling `app-infra` checkout providing `../app-infra/client-common`.

## Build And Test

From the `milon-sdk-rust` directory:

```bash
cargo check --workspace
cargo test --workspace
cargo fmt --all -- --check
```

Networked applications require a Milon HTTP RPC endpoint. A typical local
endpoint is:

```text
http://127.0.0.1:6280/milon/v1
```

See [`Rust-SDK-usage.md`](Rust-SDK-usage.md) for provider construction,
retry/timeout behavior, transaction signing, queries, decoding, and
application APIs.

## Using The SDK Locally

Add the crates you need as path dependencies from another local crate:

```toml
[dependencies]
milon_idl_core = { path = "../milon-sdk-rust/idl-core" }
milon_idl_macro = { path = "../milon-sdk-rust/idl-macro" }
milon_local_wallet = { path = "../milon-sdk-rust/local-wallet" }
milon_primitives = { path = "../milon-sdk-rust/primitives" }
milon_provider = { path = "../milon-sdk-rust/provider" }
milon_rpc_client = { path = "../milon-sdk-rust/rpc-client" }
milon_transport = { path = "../milon-sdk-rust/transport" }
```

Use only the layers your application needs:

- For strongly typed instruction/event bindings, use `milon_idl_macro` with
  `milon_idl_core`.
- For transaction construction and wire data types, use `milon_primitives`.
- For local transaction signing, use `milon_local_wallet`.
- For node access, use `milon_transport`, `milon_rpc_client`, and
  `milon_provider`.

## IDL Bindings

IDL JSON files are stored in `milon-client/idls/`. The `idl!` macro generates typed modules
from those files and registers decoders for dynamic instruction and event
decoding.

```rust
use milon_idl_core::{DecodedInstruction, Method};
use milon_idl_macro::idl;

idl!("../milon-sdk-rust/milon-client/idls/demo.idl.json");

fn build_instruction() -> Result<milon_primitives::PackedInstruction, milon_idl_core::Error> {
	let instruction = demo::SetLabel {
		pool: Default::default(),
		label: "example".to_owned(),
	};

	instruction.pack()
}

fn decode_instruction(
	instruction: &milon_primitives::PackedInstruction,
) -> Result<DecodedInstruction, milon_idl_core::Error> {
	milon_idl_core::decode_instruction(instruction)
}
```

## Provider And RPC

The provider layer wraps an RPC client and exposes higher-level calls such as
chain metadata queries and transaction submission.

```rust
use milon_provider::ProviderBuilder;
use milon_rpc_client::RpcClient;
use milon_transport::http::HttpInvokeTransport;
use url::Url;

fn connect_provider(rpc_url: &str) -> Result<milon_provider::RootProvider, url::ParseError> {
	let transport = HttpInvokeTransport::new(Url::parse(rpc_url)?);
	let client = RpcClient::builder().transport(transport, false);

	Ok(ProviderBuilder::new().connect_client(client))
}
```

## Local Wallet Signing

`milon_local_wallet` supports multiple signature algorithms:

- `Ed25519`
- `Secp256k1`
- `Bls12381`
- `FnDsa512`

For new Milon SDK development, prefer `FnDsa512` when possible. The
[SDK usage guide](Rust-SDK-usage.md) demonstrates cross-signing a
multi-instruction transaction with multiple signers.

Typical signing flow:

1. Create or import one or more local signers.
2. Build typed instructions with IDL bindings.
3. Create a `Transaction` with a `ChainId`, stamp, payer, and instructions.
4. Build a `SigningPlan` with `AccountAuthorization` entries.
5. Call `LocalWallet::sign_transaction`.
6. Submit the signed transaction through a `Provider`.

## Repository Layout

```text
milon-sdk-rust/
  Cargo.toml          Workspace definition and shared dependencies
  milon-client/     Unified SDK facade and Milon IDL JSON definitions
  primitives/         Core chain wire primitives
  idl-core/           IDL runtime and decoder registry
  idl-macro/          IDL procedural macro
  types/              RPC method and wire value types
  transport/          Invoke transport abstraction and HTTP transport
  rpc-client/         RPC client facade
  provider/           High-level provider API
  local-wallet/       Local signing and wallet support
```

## Formatting

This repository uses `rustfmt.toml` with tabs, reordered imports/modules, and
Rust 2024 formatting style. Run formatting before sending changes:

```bash
cargo fmt --all
```

## License

Apache-2.0.
