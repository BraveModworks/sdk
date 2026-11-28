# BraveModworks SDK

Source workspace for the Rust `bms-sdk` library and `bms` command-line tools. Build and validate declarative mod bundles without installing or launching Brave. Native runtime and signed installation qualification are separate.

## Quick start

Install the Rust toolchain pinned in `rust-toolchain.toml`. From this repository root:

```sh
cargo build --locked -p bms-sdk
cargo run --locked -p bms-sdk -- lint examples/compact-layout
cargo run --locked -p bms-sdk -- test --host mock examples/compact-layout --scenario examples/fixtures/compact-layout.json
cargo test --locked -p bms-sdk
```

The example must pass validation and mock replay. The mock does not open a browser profile, access files or clipboard through a browser, or confer native permissions.

## Repository layout

| Path | Purpose |
| --- | --- |
| `crates/sdk/` | Library, CLI, tests and reviewed authoring contract |
| `schemas/` | Versioned JSON Schema contracts |
| `examples/` | Complete offline examples and replay fixtures |
| `docs/` | SDK guides and settings examples |
| `tools/export-sdk-reference.mjs` | Reviewed data-only reference export |

Start with the [declarative author walkthrough](docs/declarative-sdk.md) and [settings guide](docs/mod-settings/README.md).

## Continuous integration

Windows and Linux SDK checks run on pull requests and `main`. Hosted validation covers offline authoring and uses only this repository.

## Source ownership and availability

See [source snapshot](SOURCE-SNAPSHOT.md) for the imported source and ownership transition. Authoring contract changes use SDK pull requests. Host consumers update their pinned snapshot after review. The standalone package remains unpublished (`publish = false`).

## Licensing

The SDK crate is dual licensed under [MIT](crates/sdk/LICENSE-MIT) or [Apache-2.0](crates/sdk/LICENSE-APACHE). The SDK schemas and original examples carry their own [MIT schema notice](schemas/LICENSE) and [example notice](examples/LICENSE). The [SDK overview](docs/sdk.md) and [declarative walkthrough](docs/declarative-sdk.md) use the [MIT terms](schemas/LICENSE). Other materials are retained privately pending provenance and licensing review; no blanket license is granted for the platform, trademarks or branding. BraveModworks is independent and unofficial.
