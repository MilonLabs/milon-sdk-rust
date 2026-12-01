# Contributing to the Milon Rust SDK

Follow the [checkout instructions](README.md#quick-start) to set up the SDK.
Install `rustfmt` and `clippy` for the pinned Rust toolchain.

1. Fork the SDK repository and branch from `main`.
2. Make focused changes. Add or update tests when you change public behavior.
3. Run the [development checks](README.md#development) for your changes. In
   your pull request, describe what changed and report the checks you ran and
   any failures you observed.

Document public API changes and update the [usage guide](Rust-SDK-Guide.md)
and [changelog](CHANGELOG.md) when users need to know about them. Changes to
IDLs, wire formats, or signing behavior should include compatibility evidence.
Use synthetic test values for keys, mnemonics, and account credentials.

Use [GitHub Issues](https://github.com/MilonLabs/milon-sdk-rust/issues) for
ordinary bugs and feature requests. Send vulnerability reports through the
[private reporting channels](SECURITY.md).

Contributions are licensed under the [Apache License, Version 2.0](LICENSE).
