# Source snapshot

The reconciled SDK starts from platform revision `704ebb6582dcf5e08c10c05b2d381761933d6490`.

The source import is limited to these paths.

- `crates/sdk`
- `schemas`
- `examples`
- `docs/sdk.md`
- `docs/declarative-sdk.md`
- `docs/mod-settings`
- `tools/export-sdk-reference.mjs`

The first reconciliation commit preserves the exact Git trees and blobs for
these paths. The follow-up author guide changes resolve local links and refresh
the reviewed reference contract. Before pinning, compare the imported paths
with the merged platform tree. This workspace retains its own Cargo workspace,
lockfile, Rust toolchain, workflows, and release-note configuration.

The standalone SDK owns authoring changes. The platform consumes an exact pin
from reviewed SDK history, including the guide and contract changes. The SDK
library remains unpublished. The [component license notices](README.md#licensing)
describe the material covered by each license. Public distribution requires
separate approval and provenance review.
