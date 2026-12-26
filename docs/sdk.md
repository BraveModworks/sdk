# Mod SDK: implemented author alpha and proposed extensions

The [declarative SDK v0.1](declarative-sdk.md) provides an offline validator,
synthetic mock host, fixture runner, starter generator and unsigned developer
bundle tools for ten fixed payload types. [Grouped settings](mod-settings/README.md)
are available in all ten templates for preview authoring. The broader guest API
below remains a proposal; these offline tools do not authorize installation or
native activation.

The platform's synthetic capability broker exercises granted
layout and settings operations, scoped events, revocation and bounded
declarative evaluation without a native browser or executable guest.

## Design principles

Stable typed capabilities, semantic events and layout intents. No browser memory addresses, native pointers, arbitrary IPC, raw browser internals or identity persistence across sessions. The broker checks all requests against grants, handle scope, current model state, limits and compatibility.

## Current declarative package

    manifest.json
    layout.json          # one fixed payload: layout, toolbar, theme, commands, sidebar, file-chooser,
                         # gestures, tab-actions, auto-hide or split-view
    settings.schema.json # optional; version 1 (tabs only) or version 2 (all templates)
    LICENSE              # optional to validator; include license for distribution
    README.md            # optional

Assets, subdirectories and executable guests are not accepted in the current
package format. The following tab-layout manifest uses a legacy fixture ID to
illustrate the contract. Keep the stable repository-derived ID produced by
`bms init` for new mods:

```json
{
  "schemaVersion": 1,
  "id": "org.example.compact-layout",
  "name": "Compact Layout",
  "version": "0.1.0",
  "sdk": ">=0.1.0 <0.2.0",
  "entry": { "kind": "declarative", "path": "layout.json" },
  "capabilities": ["ui.layout.tabs", "settings.local"],
  "slots": [{ "id": "tab-strip", "mode": "exclusive" }],
  "settingsSchema": "settings.schema.json",
  "license": "SPDX-identifier"
}
```

Strict schema: canonical ID, semver, bounded UTF-8 strings and files; reject unknown mandatory fields, duplicate IDs, absolute/escaping paths, links, dynamic dependencies and undeclared entries. Package signature belongs to verified distribution metadata, not a self-asserted manifest. Package configuration is local and namespaced per mod.

## API surface (offline experiments and proposals)

| Capability | Offline or proposed operation | Restrictions |
| --- | --- | --- |
| ui.layout.tabs | claim tab-strip slot, request bounded height/spacing | No raw drawing or security UI overlays; validated sizes, native fallback |
| ui.layout.rows | [offline author-defined row policy](declarative-sdk.md#author-defined-row-hook-policies) for semantic row hook events | Requires `ui.layout.tabs` and a separate grant; revision-bound intents and stock fallback |
| ui.layout.toolbar | offline host-owned toolbar spacing and padding policy (see declarative SDK) | No guest session, visibility, protected-control changes or native activation |
| ui.theme | offline opaque chrome palette or author-defined palette presets bound to a choice setting, with contrast validation | Non-security region only; stock for forced colors, high contrast and private windows |
| ui.events (proposed, not a manifest capability) | subscribe to approved layout/selection events | Opaque IDs; no page content, URL, title or history |
| ui.tab-groups | [offline tab group policy](declarative-sdk.md#tab-group-interaction-policies) for grouping, drag, collapse, selection and appearance | Trusted observations and revision-bound decisions; live application requires a separate grant and verified host |
| settings.local | scalar v1 (tabs) or grouped v2 (all ten templates) preview preferences | Per-mod namespace; typed host policy presets in the mock and local preview manager, plus optional `tabGroupPolicy.maxMembersSetting` integer cap binding (2–512) for compatible native hosts; no arbitrary filesystem or general native policy authority |
| ui.command | offline allowlisted toolbar and chrome context-menu buttons; synthetic scoped typed intents | Host labels/icons and trusted gestures; no arbitrary execution or page data |
| ui.sidebar | offline bounded literal-content sidebar with approved action buttons | Explicit open, free host slot, private-window refusal and no webviews or inputs |
| ui.file-chooser | offline host-owned file suggestion policy | Explicit source selection; no direct access to file paths, files or clipboard |
| ui.gestures | [offline mouse gestures](interaction-policies.md#mouse-gestures) bound to approved browser actions | Attested input in public windows; pages that use the input win; no URLs, shortcuts or page data |
| ui.tab-actions | [offline double-click and scroll actions](interaction-policies.md#tab-mouse-actions) for the tab strip | Pinned tabs and tab buttons protected by default; no tab identities |
| ui.auto-hide | [offline auto-hide timing](interaction-policies.md#bar-auto-hide) for the toolbar and bookmark bar | Always visible after a site change and during prompts, warnings and keyboard use |
| ui.split-view | [offline tiling](interaction-policies.md#split-view-tiling) for three or four tabs | Two tabs and small windows keep the native split view |

The nine host-owned policies have distinct fixed payloads and default to exclusive slots.
Only [static themes without settings](declarative-sdk.md#share-a-static-theme)
can opt into sharing the surface and accent colors.
Exclusive policies accept optional grouped v2 preview settings with `settings.local`, including [localized presentation text](mod-settings/README.md#localize-a-mods-settings); the
policy inspection commands expose the validated schema and defaults without
applying them to native behavior. See the [file chooser schema](../schemas/file-chooser.schema.json)
and [declarative SDK](declarative-sdk.md). None grants direct file or clipboard
access, guest execution or native activation authority.

First-party stack integration may need a few privileged internal operations before they can be safely exposed. Do not promise API parity until their contracts pass security and compatibility review. Sensitive fields, background network, file access and raw Win32/native calls are excluded from the initial SDK. A package can't close a tab or navigate on its own, and can't supply a URL. It can only [bind a user's mouse input](interaction-policies.md) to Brave's own close, reopen, back, forward and reload commands, which the host runs after it checks the input.

## Events and action contract

Versioned messages with request ID, mod/session identity, capability, opaque handle, bounded payload and state revision. Event subscriptions are explicit, scoped and revocable. Candidate events: window layout changed, active tab/group changed, group membership changed, user gesture intent, theme changed and mod lifecycle. Event payloads are data-minimized; stale handles/actions yield typed errors. No direct synchronous native calls from a guest. Actions are async with bounded deadlines, queue budgets and backpressure; no polling loops.

Standard error codes: PERMISSION_DENIED, UNSUPPORTED_BUILD, INVALID_HANDLE, STALE_STATE, CONFLICT, INVALID_ARGUMENT, RATE_LIMITED, MOD_DISABLED, INTERNAL. No raw memory addresses, URLs or sensitive diagnostics.

## Author workflow (offline implemented; native dev proposed)

    bms init tab-strip my-mod "https://github.com/<owner>/<repo>" "My mod" MIT
    bms lint my-mod
    bms test --host mock my-mod
    bms pack my-mod my-mod.bmsdev
    bms verify my-mod.bmsdev

See the [offline author walkthrough](declarative-sdk.md) for implemented lint,
mock testing, packing and structural verification commands. Init now creates
validated local starter projects. Substitute the current URL or `owner/repo`
of your public GitHub repository. No GitHub CLI or account authentication is required.
See the offline author walkthrough for the system HTTPS client requirement.
The SDK generates the internal package ID from the immutable GitHub repository
ID. New starter projects require a repository-derived identity. Existing legacy
package IDs remain supported by offline validation and packing.
Use `bms repository-id <owner/repo>` to retrieve the identity as JSON without
creating a project. Native dev mode remains a proposal. Unsigned developer bundles never authorize installation.
The mock replays synthetic lifecycle/settings fixtures without browser data.
The proposed native `dev` command is not implemented.

## Version policy

SDK semver independent of host and adapter; explicit capability availability and compatible version ranges. New optional capabilities can be added without changing existing contracts. Breaking API changes require major-version policy, migration notes and deprecation window. Unsupported SDK or capabilities disable installation/activation with a clear reason. Adapter compatibility is tied to actual browser identity, not SDK version.

## Experimental typed browser-hook contract

The SDK exposes `hooks::BrowserHook::TabStripRows` (wire identity
`tab-strip.rows`) for the first semantic native hook surface. Authors
request the existing `ui.layout.tabs` and `ui.layout.rows` capabilities.
The host must separately verify consent, exact adapter compatibility and
window scope. A declaration alone never activates a hook.

The event contains a revision and the bounded row model, or a null model
when the hook is unavailable. The author chooses row ordinals; the SDK's
`BrowserHookEvent::claim_rows` validates topology and fit and returns a
revision-bound `RowHookIntent`. Unknown hooks and fields are rejected.
The host must independently validate the claim against the live model.
No raw addresses, function symbols, process memory or third-party DLLs
are part of this interface. The trusted adapter owns native callbacks.

This is an offline contract with tests, not an implemented subscription
transport or a native activation guarantee. On missing support or an
invalid event/intent, keep stock behavior. Real Brave integration and
signed adapter qualification remain separate host gates.
