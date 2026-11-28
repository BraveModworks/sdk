# SDK author documentation contract

The published author reference is derived from the reviewed SDK rather than a second handwritten command list. The existing required Rust checks run `author_contract_is_current` on every normal SDK test run. It compares the CLI's actual usage, every supported starter template, validated example manifests and fixture replay, the explicit public-file allowlist, and a stable fingerprint of the SDK source and contract inputs.

When a change affects any of those inputs:

1. Update the bilingual command descriptions and supported templates in `authoring.json`, and update the existing SDK guides, schemas, examples and tests as appropriate. Document a no-visible-change review for internal refactors. Review the English and European Portuguese text for semantic parity.
2. Update the bilingual review note; describe what changed and why the current documentation covers it. Do not use a regenerated fingerprint as a substitute for review.
3. Run `cargo test --locked -p bms-sdk --test docs_contract refresh_author_contract -- --ignored --exact` to regenerate `contract.json`.
4. Run `cargo test --locked -p bms-sdk --test docs_contract` and inspect the generated diff. Commit the source and generated contract together.

Only the explicitly listed licensed schemas, example JSON and license notices may be exported. The source fingerprint is private provenance, not a public repository reference. New export paths require an independent allowlist review on the documentation site. No native capabilities, release version or publishing authority are inferred from offline validation.

Use Diátaxis for documentation structure and the Google developer documentation style guide for clear task-oriented prose. Version and compatibility statements must be based on tested, released contracts; native support must not be inferred from a mock.
## Publication

The SDK reference export workflow validates the committed contract and publishes only the listed licensed data files to the private data-only reference repository, after a merge to main. The credential-bearing publication job stays on the GitHub-hosted runner and regenerates the data-only snapshot from the exact merged revision before checking out the write-key repository; CI artifacts are evidence only. It is disabled until a dedicated reference-repository write deploy key is configured in SDK_REFERENCE_WRITE_KEY and the repository variable SDK_REFERENCE_EXPORT_ENABLED is set to true. Never grant the website repository access to the private core checkout. The receiving site independently checks the export allowlist, hashes, SDK line, and locale coverage. An incompatible contract requires a reviewed website update before publication.
