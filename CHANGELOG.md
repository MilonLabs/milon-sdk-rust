# Changelog

This file tracks user-visible changes. Entries follow the structure of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

Initial public SDK source for version `0.1.0`.

### Added

- Typed Milon application bindings, wire types, and transaction, receipt, and event decoders.
- HTTP and optional gRPC access to Milon nodes, with provider APIs for queries, simulation, and submission.
- Local wallet signing, mnemonic-based derivation, and multisignature transaction support.
- Typed access to supported indexer endpoints through the SDK facade.

### Changed

- Updated Account voting to the chain's `12401fda` contract. First votes take a proposal and return its submission transaction hash. Use `VoteProposal::proposal_hash` for subsequent votes and lookups.
- Vote metadata now exposes `proposal_hash` and `proposal_tx_hash`. The SDK also decodes `VoteExecuted` from execution receipts.
- Social community methods and community hongbao queries now use DID addresses. Invitations require both signatures and administrator-paid gas. Use `RemoveCommunityMembers` to remove one or more members.
- Social receipt decoding supports `CommunitySettings`, and Identity and DEX bindings recognize the new `DidSubjectType::Community` variant.
