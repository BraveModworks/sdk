# BraveModworks SDK

Build and validate declarative mods without installing or launching Brave. The SDK provides the Rust `bms-sdk` library and `bms` command-line tools.

## Quick start

Install the Rust toolchain pinned in `rust-toolchain.toml`. From this repository root:

```sh
cargo build --locked -p bms-sdk
cargo run --locked -p bms-sdk -- lint examples/compact-layout
cargo run --locked -p bms-sdk -- test --host mock examples/compact-layout --scenario examples/fixtures/compact-layout.json
cargo test --locked -p bms-sdk
```

The example must pass validation and mock replay. The mock does not open a browser profile, access files or clipboard through a browser, or confer native permissions.

One package works on Windows and Linux. You don't build, pack or publish a
version per system. See [one package for Windows and Linux](docs/declarative-sdk.md#one-package-for-windows-and-linux).

For new mods, create a public GitHub repository first and run
`bms init <template> <new-directory> <repository-url|owner/repo> <name> <license>`.
The SDK derives the stable package ID from GitHub. Existing legacy projects
can still be validated and packed offline.

## Repository layout

| Path | Purpose |
| --- | --- |
| `crates/sdk/` | Library, CLI, tests and reviewed authoring contract |
| `schemas/` | Versioned JSON Schema contracts |
| `examples/` | Complete offline examples and replay fixtures |
| `docs/` | SDK guides and settings examples |
| `tools/export-sdk-reference.mjs` | Reviewed data-only reference export |

Start with the [declarative author walkthrough](docs/declarative-sdk.md) and [settings guide](docs/mod-settings/README.md).

To add mouse gestures, tab mouse actions, auto-hiding bars or split view for up to four tabs, see [gestures, tab actions, auto-hide and split view](docs/interaction-policies.md).

Tab-strip authors can also declare [row hook policies](docs/declarative-sdk.md#author-defined-row-hook-policies) and [tab group interaction policies](docs/declarative-sdk.md#tab-group-interaction-policies), including optional drag presentation. These policies are validated offline; native grants, compatibility and activation are separate host decisions.

## Continuous integration

Windows and Linux SDK checks run on pull requests and `main`. Hosted validation covers offline authoring and uses only this repository.

## Source ownership and availability

Open a pull request here for SDK or authoring contract changes. Host consumers update their pinned commit after review. See the [source snapshot](SOURCE-SNAPSHOT.md) for import provenance and [Security](SECURITY.md) for private vulnerability reporting.

## Licensing

The repository's original tooling and other material use the [Apache License 2.0](LICENSE) where a component license does not apply. See [NOTICE](NOTICE) for project credit.

- The SDK crate and CLI are available under [MIT](crates/sdk/LICENSE-MIT) or [Apache-2.0](crates/sdk/LICENSE-APACHE), at your option.
- The author guides, [schemas](schemas/LICENSE), and [examples](examples/LICENSE) use MIT.
- Preserve applicable third-party notices. BraveModworks and Brave marks remain with their respective holders.
