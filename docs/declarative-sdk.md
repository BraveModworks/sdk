# Declarative SDK v0.1 (offline author alpha)

The Rust crate `bms-sdk` implements a local validator, deterministic mock host,
fixture runner and unsigned developer bundle tools. It is **not** a signed
package installer, native adapter, capability broker, or executable guest runtime.

## Author walkthrough

From the workspace root, copy `examples/compact-layout` to a new directory
outside the example, edit its manifest name and layout dimensions, and run
these commands against the copy. The example itself is runnable:

```sh
cargo run --locked -p bms-sdk -- lint examples/compact-layout
cargo run --locked -p bms-sdk -- test --host mock examples/compact-layout
cargo run --locked -p bms-sdk -- test --host mock examples/compact-layout --scenario examples/fixtures/compact-layout.json
cargo run --locked -p bms-sdk -- pack examples/compact-layout compact-layout.bmsdev
cargo run --locked -p bms-sdk -- verify compact-layout.bmsdev
```

The output must be a new file outside the source package. The CLI refuses
overwrite. Use two directories in the ordinary mock test to exercise rejection
of competing exclusive slot claims. An error exits nonzero. The mock never
starts Brave, opens a profile or invokes native operations.

## One package for Windows and Linux

Build, submit and release one `.bmsdev` file. It works on every supported
platform, currently `windows-x64` and `linux-x64`. There is nothing to compile
and no per-system manifest field, folder or download.

- A package contains declarative data only. The host on each platform turns the
  same values into native work.
- One commit gives the same bundle and SHA-256 wherever you pack it, including
  Git checkouts that use Windows line endings.
- `bms lint` and `bms inspect` list the platforms a package covers.
- Shortcuts use the same `Ctrl`, `Alt` and `Shift` names everywhere.
- Fonts are the only values that can differ. `bms lint` prints a note when a
  font setting defaults to a font that usually comes with one system. The note
  doesn't make the package invalid.

In `listing.json`, `compatibility.platforms` lists the platforms the package is
meant for, and `testedBraveBuilds` the builds you tested. Neither splits the
package:

```json
"compatibility": { "platforms": ["windows-x64", "linux-x64"], "testedBraveBuilds": [] }
```

A supported package doesn't guarantee that a host can apply it. Each host
checks its own Brave build, grants and native adapter. The BraveModworks manager
runs on Linux, but it can't apply mods to Brave there yet.

## Create a local author project

The SDK's `project::create_project` API and `bms init` command generate a
validated manifest and one fixed declarative payload in a **new** directory.
Create a public GitHub repository first. Use its current URL or `owner/repo`
in place of the example below. No GitHub CLI or GitHub sign-in is required. The lookup uses
GitHub's anonymous HTTPS API and the operating system's curl client (included
with current Windows; available as a standard system package on other SDK
platforms). Private or missing repositories are rejected. If GitHub limits
requests, retry later. Only the explicit repository lookup in `init` or
`repository-id` contacts GitHub; lint, mock tests, pack and verify remain offline.

```sh
cargo run --locked -p bms-sdk -- init tab-strip my-mod "https://github.com/<owner>/<repo>" "My mod" MIT
cargo run --locked -p bms-sdk -- lint my-mod
cargo run --locked -p bms-sdk -- test --host mock my-mod
cargo run --locked -p bms-sdk -- pack my-mod my-mod.bmsdev
```

Supported template IDs: `tab-strip`, `toolbar`, `theme`, `commands`,
`sidebar`, `file-chooser`, `gestures`, `tab-actions`, `auto-hide`,
`split-view`. The SDK validates generated identity, version,
license declaration, capability, slot and payload before writing anything.
The CLI starts at version 0.1.0; the typed API accepts the author's version.
The generated internal ID is `github.repository.r` followed by the immutable
numeric GitHub repository ID. Renaming the repository does not change this ID;
use its current URL for a new lookup. No domain name or website is needed.
New projects cannot use a custom reverse-DNS ID or a manually entered numeric
package ID in `bms init`. For typed authoring, resolve the repository with
`github_repository::resolve` and construct a `ProjectSpec::for_repository`.
`create_project` accepts a previously resolved canonical package ID for
offline callers and synthetic fixtures, but rejects legacy and malformed
IDs. This check is syntactic; it does not establish repository ownership.
Existing projects with legacy IDs can still be validated, edited and packed
offline. Keep existing manifest IDs unchanged and use the reviewed repository
in `listing.json` when submitting a mod. Catalog review independently binds
generated IDs to the verified repository ID.

To obtain the same repository identity for authoring automation without
creating files, run:

```sh
bms repository-id <owner/repo>
```

For example, the following synthetic JSON illustrates the output shape:

```json
{"repository_full_name":"owner/repo","repository_id":123,"package_id":"github.repository.r123"}
```

This is public repository metadata, not proof of ownership or authorization.
No free-form capability or executable template is accepted. A blank draft
must select a supported payload before it can become a valid package.

The caller chooses the destination; it must be a new directory under an
existing regular parent. The trusted desktop host must obtain the destination
through a native dialog, not a webview-provided path. Existing files and
directories are never overwritten. Invalid input creates nothing; an I/O
failure may leave a partial project, which must be inspected before retrying.
This is local author tooling, not protection against concurrent hostile
filesystem modifications. The manifest's license is only the author's
declaration: add appropriate license text before submission, preserve notices
for reused material, and submit via the reviewed catalog workflow. The API
does not install, sign, publish, launch Brave, or grant any permission.

Existing `load_directory`, `pack_directory`, `write_package`, mock and
verification APIs handle opening, validation and export. The local manager's
Developer Studio now provides a persistent project registry, native directory
selection, validated manifest/settings edits and unsigned export or synthetic
preview. Live isolated runtime preview and reviewed submission integration
require separate host qualification.

## Supported subset and schemas

Editor-friendly JSON Schema 2020-12 definitions are in [schemas](../schemas/):
[manifest](../schemas/manifest.schema.json),
[layout](../schemas/layout.schema.json),
[settings](../schemas/settings.schema.json) and
[mock fixture](../schemas/mock-fixture.schema.json). These specify structural
constraints. The Rust validator is authoritative for UTF-8 byte limits,
duplicate JSON fields, stable semantic-version parsing and compatibility,
cross-file consistency, unique setting IDs, integer bounds and lifecycle.

- Schema version 1; stable generated GitHub-based IDs or existing canonical lowercase IDs, stable
  semantic versions, explicit bounded SDK ranges (`>=0.1.0 <0.2.0`).
- Only `entry.kind=declarative` with fixed path `layout.json` for tab mods.
- Separate host-owned policies are supported offline: [file chooser](../schemas/file-chooser.schema.json)
  (BMSDEV02), toolbar spacing (BMSDEV03), chrome theme (BMSDEV04) and typed
  chrome commands (BMSDEV05) and sidebar panels (BMSDEV06). None can activate a guest.
- [Gestures, tab actions, auto-hide and split view](interaction-policies.md)
  (BMSDEV07 to BMSDEV10) are also host-owned policies, with their own fixture steps.
- For tab layouts, exactly one exclusive `tab-strip` slot and `ui.layout.tabs` capability.
- The optional experimental `ui.layout.rows` declaration requests synthetic
  row operations. The host must grant explicit consent. The declaration does
  not change the static mock layout or package format.
- Layout JSON: integer `tabHeightPx` (28–48) and `tabGapPx` (0–8).
  These are provisional mock bounds, not verified browser dimensions.
- Optional fixed `settings.schema.json` with `settings.local` capability.
  Version 1 supports 1–32 uniquely named boolean or bounded integer fields.
  Version 2 supports ordered [grouped settings](mod-settings/README.md) for
  offline developer previews. Both versions use the same BMSDEV01 container.
  Host policy entries also accept version 2 with their own capability and
  `settings.local`; version 1 remains exclusive to tab layouts. A declared
  choice can select a [host policy preset](#settings-bound-host-policy-alternatives)
  in preview. Settings cannot grant browser access.
- The synthetic host scopes reads/writes to the active mod, validates types and
  bounds, initializes defaults on enable and discards settings on disable.
  Settings do not dynamically bind to layout dimensions in this version.
- Optional [settings translations](mod-settings/README.md#localize-a-mods-settings) localize presentation labels without changing values or permissions.
- Use `bms settings-lint` to validate grouped settings at authoring time.
  The grouped mock preview uses the schema carried in the validated bundle.
  The scalar broker grant continues to accept version 1.
- Mock fixtures specify up to 128 ordered enable, disable, set, assertSetting,
  assertLayout, assertFileChooser, assertToolbar, assertToolbarStock,
  assertTheme, assertThemeStock, assertCommands, assertCommandsStock,
  openSidebar, closeSidebar, assertSidebar and assertSidebarStock operations. They run on fresh stock state and must exercise
  enable/disable and end at stock. There is no polling, real browser event
  subscription, persistence or asynchronous IPC.
- Each source file at most 64 KiB and UTF-8. Optional README.md and LICENSE
  are preserved; other entries, directories, assets, guest code, arbitrary
  drawing, network and external path capabilities are rejected.

### Inspect native host policies for developer previews

The read-only commands `bms theme-policy`, `bms commands-policy` and
`bms sidebar-policy` accept a validated unsigned `.bmsdev` file of the
matching policy kind. Like `chooser-policy` and `toolbar-policy`, they emit
JSON with schema version, package ID/version, full bundle SHA-256 and a
typed `policy` object. Theme colors are normalized to uppercase
`#RRGGBB`; command and sidebar field names and values retain their
declarative schema. Wrong-kind, malformed and corrupt bundles are rejected
without a policy result.

When a host policy bundle declares grouped settings, every policy inspection
command additionally returns `settings.schema` (the validated normalized form)
and `settings.defaults` (a map from field keys to validated defaults).
Bundles without settings retain the previous output shape. The output
contains no saved user values, and no settings value is applied to the
native policy. For any settings-bound host policy payload, `policy.schemaVersion` is 2 and
`policy` contains the validated `setting` and `presets` rather than a fixed
policy. Consumers must recognize the version and refuse unsupported shapes.
Existing catalog review and guest grants are unchanged.

Both `signature_verified` and `activation_authorized` are always false.
These commands only prepare data for independently trusted developer
previews. They do not render UI, dispatch commands, launch browsers,
install mods, or satisfy any native consent or compatibility gate.

The local directory reader rejects symlinks and Windows reparse points at
the root and individual entries. It is **not** a secure extraction mechanism for
hostile or concurrently changed directories, does not attest ancestor paths
or hard-link provenance, and must not be reused as an installer. License
metadata is syntactically checked, not an SPDX/license-policy decision.

## Unsigned developer bundle v1 (tab layouts)

The experimental `.bmsdev` format is deliberately not an installable or
publishable package. It contains eight ASCII magic bytes (`BMSDEV01`), then
five entries in fixed order: manifest, layout, settings schema, README, LICENSE.
Each entry starts with a little-endian u32 byte length followed by exact source
bytes. The absent marker is 0xffffffff; manifest and layout are required.
Each entry is capped at 65,536 bytes, and the total is capped at 327,740 bytes.
The last 32 bytes are SHA-256 of all preceding bytes.

Identical source text produces identical bundle bytes on every platform.
Packing stores CRLF line endings as LF, because Git on Windows can check text
out with CRLF; the source files stay as they are. Bundles that contain CRLF
still verify. There are no paths, timestamps, compression, archives, executable entries or extraction operations.
Verification checks the bounds, checksum, exact format and semantic contract.
The embedded checksum detects accidental corruption, **not authenticity**:
anyone can recompute it. A trusted signed distribution format, publisher
identity, revocation, rollback protection and installation belong to the
separate package-trust and manager designs. No signature or activation
authority is implied by this tool.

## Host-owned toolbar spacing policy

A separate declarative package uses a fixed `toolbar.json` entry,
`ui.layout.toolbar`, and the exclusive `toolbar` slot. It may declare
grouped preview settings, but cannot request tab operations, guest execution
or other browser capabilities. The
[toolbar schema](../schemas/toolbar.schema.json) supports a static version 1
policy with integer `buttonGapPx` (0–8) and `horizontalPaddingPx` (4–16), or
version 2 settings-bound presets of those policies. The host
interprets these as spacing between eligible ordinary toolbar controls and
padding around that eligible region. The bounds are provisional mock values.

The policy cannot select, hide, move, resize or restyle security indicators,
address/origin UI, menu/window controls or accessibility affordances. It
cannot provide URLs, commands, arbitrary drawing, files or code. A future
trusted native adapter must retain native minimum control sizes, protected
regions, DPI/accessibility behavior and stock fallback, with explicit user
consent and exact-build compatibility evidence before applying it.

The SDK currently supports lint, mock enable/disable and assertions, pack,
verify and inspect. For example:

```sh
cargo run --locked -p bms-sdk -- lint examples/toolbar-spacing
cargo run --locked -p bms-sdk -- test --host mock examples/toolbar-spacing --scenario examples/fixtures/toolbar-spacing.json
cargo run --locked -p bms-sdk -- pack examples/toolbar-spacing toolbar-spacing.bmsdev
cargo run --locked -p bms-sdk -- verify toolbar-spacing.bmsdev
```

The mock exposes the current policy while enabled and no override when stock.
It is a single-active-package model, not a live multi-slot compositor.
`assertToolbar` compares the exact validated policy; `assertToolbarStock`
checks no toolbar override. These are synthetic checks, not rendered geometry.

BMSDEV03 retains the bounded five-slot encoding: manifest, toolbar policy,
optional settings, optional README and LICENSE. Existing bundles without
settings remain valid; relabeling cannot change the
manifest entry kind. The guest broker rejects host-only entries even with no
grants. Author-template support, manager rendering, catalog ingestion,
signed installation and native activation are separate gates. No example
mod is installed by default.

## Settings-bound host policy alternatives

All nine host policy kinds accept version 2 alternatives bound to an explicit
unconditional grouped `select` or `choice` field. Each option must have exactly
one complete, individually valid version 1 policy. Authors choose the names,
values and default in their schema; no core name list is required.

Preset entries contain a `value` and a `policy` for every kind except theme. Theme entries retain the `value` and `palette` wire format.
See the complete [toolbar](../examples/toolbar-presets),
[sidebar](../examples/sidebar-presets), [chooser](../examples/chooser-presets)
and [commands](../examples/command-presets) examples.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/toolbar-presets --scenario examples/fixtures/toolbar-presets.json
cargo run --locked -p bms-sdk -- test --host mock examples/sidebar-presets --scenario examples/fixtures/sidebar-presets.json
```

All alternatives are validated before packing. Mock `setForm` and `resetForm`
resolve the selected policy; `assertChooserPolicy` compares the exact chooser
policy. A changed form retires any open mock sidebar, which must be explicitly
reopened with a fresh gesture. Invalid and unchanged edits leave it intact.
The local manager restores validated saved overrides into the mock.

Fixed-policy SDK getters refuse all version 2 alternatives, including themes;
use the corresponding `*_presets` metadata or the synthetic host. Fixed native
chooser/command/sidebar coordinators reject these bundles even with an approved
digest. Settings-aware native consumers need their own consent, scope,
lifetime, recovery and exact-build qualification. No new grant, data access,
executable code or native activation is implied.

## Host-owned theme policy

A `theme.json` entry declares `ui.theme`. The starter template uses the
exclusive `chrome-theme` slot. See [the schema](../schemas/theme.schema.json) and
[example](../examples/chrome-theme). Four opaque sRGB #RRGGBB tokens
(surface, foreground, accent and accentForeground) describe an eligible
non-security chrome region. The authoritative SDK rejects palettes with
foreground/surface or accentForeground/accent contrast below 4.5:1, and
accent/surface contrast below 3:1. Contrast uses relative sRGB luminance.
These are minimum color-pair checks, not proof of accessible rendering.
The host must never modify address/origin, certificate, permission, warning,
private-window, system or other protected surfaces. Forced colors and high
contrast always retain stock; native adapters must additionally verify actual
rendered states, focus and accessibility. No opacity, gradients, CSS, images
or arbitrary rendering.

Version 1 declares one static palette. Version 2 binds multiple author-owned
palettes to an unconditional grouped `select` or `choice` setting. For each
setting option there must be exactly one preset with the identical value and
a complete valid version 1 palette; all palettes must pass contrast checks,
including those not selected. The schema's default determines the initial
palette. The preset names are entirely author-defined. A font-source select,
conditional field, missing/duplicate mapping or undeclared option is refused.

See the [theme presets example](../examples/theme-presets), including its
settings schema, theme payload and mock scenario:

```sh
cargo run --locked -p bms-sdk -- lint examples/theme-presets
cargo run --locked -p bms-sdk -- test --host mock examples/theme-presets --scenario examples/fixtures/theme-presets.json
```

The mock resolves the palette from validated grouped values. Fixture steps
`setForm` and `resetForm` edit/reset grouped settings in the active mock;
`assertTheme` compares the resolved palette and `assertThemeStock` checks
stock after disable, in a private window or with a trusted accessibility
override. The local manager restores digest-bound saved overrides when an
unsigned preview is explicitly enabled; no real Brave surface is affected.
The BMSDEV04 encoding is unchanged. Older SDKs reject the version 2 payload.
No guest access, new capability or native activation authority is granted.

### Share a static theme

Start from [the static example](../examples/chrome-theme). Keep a full
version 1 palette in `theme.json` and declare only `ui.theme`. Use one of these
`slots` arrays in `manifest.json`.

To supply `surface` and `foreground`, use

```json
[{ "id": "chrome-theme.surface", "mode": "shared-v1" }]
```

To supply `accent` and `accentForeground`, use

```json
[{ "id": "chrome-theme.accent", "mode": "shared-v1" }]
```

Shared themes cannot declare settings or presets. Older validators reject the
new slots. Each theme uses its complete palette alone, including in the mock.
A host can pass the validated `theme_claim()` and `theme()` pairs to
`bms_sdk::compose_theme`. One surface and one accent combine in either order.
Duplicate claims, any overlap with an exclusive theme, and combinations
below the contrast limits fail. The host still checks permissions and calls
`ThemePolicy::effective` for private windows and accessibility overrides.

## Host-owned chrome commands

A fixed commands.json entry declares ui.command and the exclusive
chrome-commands slot. See [the schema](../schemas/commands.schema.json) and
[example](../examples/chrome-commands). Up to eight unique action/placement
pairs can place host-owned buttons in the toolbar or browser chrome context
menu (not page/content context menus). Initial typed actions: zoomIn,
zoomOut, resetZoom, toggleBookmarkBar and openFind. The host controls labels,
icons, accessibility names, enabled state and native command mapping; authors
cannot supply text, SVG, URLs, shortcuts, code or arbitrary command IDs.

CommandSession is a synthetic trusted-host lifecycle model. It requires
independent consent for the validated package, a non-private window, a unique
opaque session lifetime, and current target generation. Each invocation
requires a fresh strictly increasing event ID, exact declared action and
placement, an attested user gesture and native enabled state. Denied events
within the current scope consume their ID. Target changes invalidate old
callbacks; revoke is terminal. The return value is a typed intent only.
There is no native command execution, access to active page data, queue,
polling or executable handler. A native adapter must attest the same facts
and independently validate the current target on the UI thread.

BMSDEV05 is an unsigned offline developer bundle. Mock assertions cover
registry contents and restoration. The SDK tests cover invocation consent,
wrong scopes, disabled actions, duplicates, stale generations and revocation.
Both formats retain the five-slot layout with optional grouped settings; earlier
bundle encodings are unchanged. Older tools must refuse unknown formats.
Neither format is approved for the signed catalog, installed by default or
an authorization to activate a native mod.

Both example directories use the same lint, test --host mock --scenario,
pack, verify and inspect workflow described above, with matching fixtures in
examples/fixtures/.

The platform's digest-scoped coordinator handles command and sidebar
activation checks. Executing actions in Brave requires a qualified live
adapter.

## Host-owned sidebar panels

A fixed sidebar.json entry declares ui.sidebar and the exclusive
chrome-sidebar slot. The [schema](../schemas/sidebar.schema.json) and
[reading sidebar example](../examples/reading-sidebar) allow a left or right
side preference and integer width of 220-480 px. Up to 12 ordered heading,
text or action blocks are allowed. Headings and text are non-empty,
single-line literals bounded to 80 and 256 UTF-8 bytes respectively, with a
1,024-byte aggregate text limit. Controls, bidi formatting, invisible
separators and angle brackets are refused. The host renders text literally
with no HTML, Markdown, URL auto-linking, markup, external assets or editable
inputs. The host must visibly distinguish author content from browser
security UI, never use it to request credentials, and enforce native
accessibility, available space and review policy. Static text validation is
not a guarantee that author content is trustworthy.

Action blocks select unique actions from the same five approved chrome
commands. The host supplies labels, icons, enabled state and localization.
The separate sidebar package may declare grouped preview settings, but cannot
request guest code or tab operations. Existing commands.json packages cannot
declare sidebar placements.

The panel is closed after enable. A synthetic SidebarSession requires
explicit trusted opening gesture, free host slot, exact package consent,
non-private window and a nonzero target generation. It shares the
command-session lifetime, target and event replay checks; an activation
returns only a typed intent. Closing, disabling, revocation or losing the
host slot must discard the open lifetime. A private view returns stock.
Reopening creates a new lifetime, so stale callbacks cannot cross opens.
The real host must attest visibility, current target and native enabled
state on the UI thread, arbitrate with native panels and restore native
appearance on close. No real browser is launched by this API.

The BMSDEV06 bundle retains the bounded five-entry encoding with optional
grouped settings. Existing package formats and signed catalog acceptance are
unchanged. The mock exercises explicit open/close, private-window stock
appearance and stock restoration on disable:

    cargo run --locked -p bms-sdk -- test --host mock examples/reading-sidebar --scenario examples/fixtures/reading-sidebar.json

Native panel rendering and action dispatch, accessibility evidence, author
template support and signed catalog eligibility remain separate gates.

## Integration gates

The offline author subset is implementable and testable without native code.
Real browser semantics, native accessibility, conflict arbitration across
capabilities, executable guests and signed installation remain gated on
first-party tab-stack migration, independent broker/security review and
package trust. Do not enable community code on the basis of mock results.

## Author-defined row hook policies

For a tab-strip mod that reacts to the active native group, request both
`ui.layout.tabs` and `ui.layout.rows` in the manifest, then add a
`rowPolicy` to the existing `layout.json`:

```json
{
  "tabHeightPx": 32,
  "tabGapPx": 2,
  "rowPolicy": {
    "version": 1,
    "rules": [
      { "group": "activeGroup", "minMembers": 2, "row": 1 }
    ]
  }
}
```

Rules are evaluated in order for each movable visible tab; the first matching
rule wins. An unmatched item stays on row zero. Selectors are `any`,
`ungrouped`, `grouped`, `activeGroup` and `inactiveGroup`.
`minMembers` counts visible group members (an ungrouped tab counts as one).
The active group is the group of the active visible tab. Headers and fixed
items stay on row zero, and a group with an immovable member stays on row zero.
Use at most eight rules and rows 0 through 3. Occupied rows must be contiguous
and the whole assignment must fit. Unavailable models, all-zero assignments,
or a plan that cannot fit leave stock layout. No browser membership, tab
identity, native address or executable code can be specified.

The SDK validates the policy during lint, pack and verify. The Rust
`ValidatedMod::row_policy` accessor and `RowPolicy::evaluate` consume the
typed hook event and produce a revision-bound intent under the strict
minimum-width fit contract, or no intent for stock. For dense windows,
`RowPolicy::evaluate_compressed` and `plan_rows_compressed` support up to 512
visible items and 255 tab groups per window by evenly compressing crowded rows
across the available strip width instead of falling back to stock. The host
must enforce grants, target lifetime and exclusive slot ownership. This is an
offline author contract; real browser activation and event delivery are
separately qualified. The existing static layout and bundle format remain valid
without a policy.

## Tab group interaction policies

Add `ui.tab-groups` to a tab-strip manifest that declares `ui.layout.tabs`.
Set `tabGroupPolicy` in `layout.json`. You can combine it with the row policy
above by also declaring `ui.layout.rows`.

```json
{
  "tabHeightPx": 32,
  "tabGapPx": 2,
  "rowPolicy": {
    "version": 1,
    "rules": [{ "group": "activeGroup", "minMembers": 2, "row": 1 }]
  },
  "tabGroupPolicy": {
    "version": 1,
    "drag": {
      "dwellMs": 250,
      "reorderMembers": true,
      "holdOtherTabs": true,
      "animateMemberReorder": true,
      "unstackToPrimary": true,
      "dissolveUnnamedSingleton": true
    },
    "collapseInactive": true,
    "restoreLastActive": true,
    "ungroup": true,
    "appearance": { "memberCount": true, "representative": true }
  }
}
```

- `drag` enables center-dwell grouping and transfer to an existing group.
  Set `dwellMs` to an integer from 100 through 1000. Edge drops by ungrouped
  tabs retain native reorder. A grouped tab released over a group before the
  dwell completes stays in its original group.
- `holdOtherTabs` keeps other tabs in place during an eligible drag and
  applies reorder only on release. A drag that leaves the supported strip
  returns control to the browser.
- `animateMemberReorder` animates only the released member within its group.
  It requires `reorderMembers`; the host respects the system motion preference.
- `reorderMembers` allows before and after placement within the expanded
  group. `unstackToPrimary` allows dropping a member back to the primary row.
  With `dissolveUnnamedSingleton`, a transfer or removal may also dissolve an
  unnamed, unsaved group with one remaining member.
- `collapseInactive` keeps inactive groups compact and expands the active
  group before any further collapse. `restoreLastActive` selects the last
  surviving active member on native header activation, or the first
  surviving member. `ungroup` describes handling for a native Ungroup command.
- `appearance.memberCount` requests the native member-count badge on an
  unnamed, unsaved group header. `appearance.representative` requests that
  header's outlined tab presentation with native color, title and icon.
- `maxMembers` sets an optional fixed per-group tab limit from 2 through 512
  (defaults to 512 when omitted). `maxMembersSetting` binds that limit to a
  declared integer field in `settings.schema.json` (grouped v2 `number` or
  scalar v1 `integer`, with bounds within 2 through 512 and no `showIf`
  condition; requires `settings.local` and `settingsSchema` in the manifest).

The boolean options default to false. Enable at least one feature. The SDK
checks the policy during lint, pack and verify. The Rust
`ValidatedMod::tab_group_policy` accessor exposes the validated policy for
host integration, and `ValidatedMod::resolve_tab_group_max_members` resolves
the effective per-stack limit from the declared policy or an optional validated
setting override. `GroupDrag` evaluates trusted hit-test samples. The policy
also evaluates collapse, activation, ungroup and appearance on a current
synthetic model of at most 512 tabs and 255 groups.

A host must separately grant the capability in the exclusive tab-strip slot.
It owns hit testing, gesture capture, native membership, header rendering and
remembered selection within each strip lifetime. It must resolve current
opaque IDs, reject stale revisions and cancel capture or restore stock on
scope loss. The SDK provides offline decisions. Live Brave activation and
isolated browser qualification are pending.
