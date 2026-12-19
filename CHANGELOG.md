# Changelog

This file tracks user-visible changes. Entries follow the structure of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

Initial public SDK source for version `0.1.0`.

### Added

- Added ordered failover for HTTP and gRPC Invoke, including pinned multi-step reads, and canonical block evidence verification for indexers.
- Added App 14 bridge bindings, instruction decoding and error lookup. Withdrawal reservations now carry the optional fee sequence. Updated the system and token IDLs to match the bridge-enabled chain.

- Typed Milon application bindings, wire types, and transaction, receipt, and event decoders.
- HTTP and optional gRPC access to Milon nodes, with provider APIs for queries, simulation, and submission.
- Added `Provider::node_capability`, `Provider::get_epoch_info`, and `Provider::validator_locations` for node RPC methods 30, 35, and 300.
- Local wallet signing, mnemonic-based derivation, and multisignature transaction support.
- Typed access to supported indexer endpoints through the SDK facade.

### Changed

- Updated Account voting to the chain's `12401fda` contract. First votes take a proposal and return its submission transaction hash. Use `VoteProposal::proposal_hash` for subsequent votes and lookups.
- Vote metadata now exposes `proposal_hash` and `proposal_tx_hash`. The SDK also decodes `VoteExecuted` from execution receipts.
- Social community methods and community hongbao queries now use DID addresses. Invitations require both signatures and administrator-paid gas. Use `RemoveCommunityMembers` to remove one or more members.
- Social receipt decoding supports `CommunitySettings`, and Identity and DEX bindings recognize the new `DidSubjectType::Community` variant.
- Synced the chain IDL with Milon `db8e4353`. Hongbao uses App ID 8, including its instructions, errors, events, and resources.
- Synced the official IDL index, System and Token bindings with Milon `883f974e`. App 14 remains available as a supplemental binding for bridge-enabled nodes.
- Synced SFT, Social, and Token with Milon `703602d2`. SFT totals use `u64`, `FollowSponsor` returns `owner` and `active`, and Token updates write the full metadata resource. Archived receipts retain decoding for the previous layouts.
- Resource decoding by a built-in type tag now reports the payload type, such as `B256`, independently of application registration order.
- Wallet requests support per-instruction gas payment ahead of the default payer and application sponsorship. Payer-only accounts set bit 63. Use `SigningPlan::without_default_payer()` for separate instruction payers or sponsored transactions.
- Multisig slot insertion keeps signatures in slot order and returns an error for invalid or duplicate slots.

### Removed

- Keyless application bindings and signer identities.
- SFT backfill and status methods were removed from the typed bindings. Use `TotalBalanceOf` and `TotalSupply` for current queries.
