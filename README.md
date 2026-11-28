# BraveModworks SDK

Independent staging workspace for the Rust `bms-sdk` library and `bms` command-line tools. Build and validate declarative mod bundles without installing or launching Brave. This is an offline authoring preview, not a native runtime or signed installer.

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

Start with the [declarative author walkthrough](docs/declarative-sdk.md) and [settings guide](docs/mod-settings/README.md). Some links in the imported guides refer to the separate host implementation and are not included in this staging snapshot.

## Continuous integration

Windows and Linux SDK checks run on pull requests and main. The approved runner-routing configuration can switch private, trusted branches to verified free fallback capacity; no credentials to the host platform are required. The hosted validation is offline-authoring evidence, not native compatibility certification.

## Source ownership and availability

See [source snapshot](SOURCE-SNAPSHOT.md) for the imported revision and migration status. Until the platform dependency cutover, the existing platform SDK is authoritative. Do not independently extend or publish this snapshot. The standalone package remains unpublished (`publish = false`); offline validation is not native compatibility certification.

## Licensing

The SDK crate is dual licensed under [MIT](crates/sdk/LICENSE-MIT) or [Apache-2.0](crates/sdk/LICENSE-APACHE). The SDK schemas and original examples carry their own [MIT schema notice](schemas/LICENSE) and [example notice](examples/LICENSE). The original SDK guides have the MIT license. Other materials are retained privately pending provenance and licensing review; no blanket license is granted for the platform, trademarks or branding. BraveModworks is independent and unofficial.
