# SDK author documentation contract

The author reference is derived from the reviewed SDK. Normal SDK test runs include `author_contract_is_current`. It compares the CLI's actual usage, every supported starter template, validated example manifests and fixture replay, the explicit public-file allowlist, and a stable fingerprint of the SDK source and contract inputs.

When a change affects any of those inputs:

1. Update the bilingual command descriptions and supported templates in `authoring.json`, and update the existing SDK guides, schemas, examples and tests as appropriate. Document a no-visible-change review for internal refactors. Review the English and European Portuguese text for semantic parity.
2. Update the bilingual review note; describe what changed and why the current documentation covers it. Do not use a regenerated fingerprint as a substitute for review.
3. Run `cargo test --locked -p bms-sdk --test docs_contract refresh_author_contract -- --ignored --exact` to regenerate `contract.json`.
4. Run `cargo test --locked -p bms-sdk --test docs_contract` and inspect the generated diff. Commit the source and generated contract together.

Only the explicitly listed licensed schemas, example JSON and license notices may be exported. The source fingerprint is private provenance, not a public repository reference. New export paths require an independent allowlist review on the documentation site. No native capabilities, release version or publishing authority are inferred from offline validation.

Use Diátaxis for documentation structure and the Google developer documentation style guide for clear task-oriented prose. Version and compatibility statements must be based on tested, released contracts; native support must not be inferred from a mock.
## Publication

The SDK validation workflow produces a data-only export from the checked revision. A reference update uses a reviewed export from an exact merged SDK commit and contains only the allowlisted schemas, example JSON, license notices, contract, and provenance. The receiving site independently checks the allowlist, hashes, SDK version line, and locale coverage. An incompatible contract requires a reviewed website update before publication.
