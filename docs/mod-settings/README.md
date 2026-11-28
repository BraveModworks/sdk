# Grouped mod settings

A tab layout or host policy developer bundle can carry groups and twelve control types in
`settings.schema.json` with `"schemaVersion": 2`. Add the version to an
existing grouped authoring document and use the fixed schema path and
`settings.local` declaration in the manifest. The
[package schema](../../schemas/settings.schema.json) also accepts version 1
scalar values. Older SDKs reject version 2.

Host policy bundles (file chooser, toolbar, theme, commands and sidebar)
accept only grouped version 2, with their original capability and
`settings.local`. For example, copy `examples/file-chooser` to a new project,
add `"settingsSchema": "settings.schema.json"` to its manifest, and add
`"settings.local"` to its capabilities. Copy the
[appearance settings example](examples/file-chooser.settings.schema.json)
to the project's `settings.schema.json`. A select field can contain up to
100 author-defined choices; no built-in list of theme names is required.
Lint and pack the project as usual. `bms chooser-policy` on the new bundle
returns the validated form and default values in `settings.schema` and
`settings.defaults` alongside the unchanged policy. These are preview
metadata: settings do not grant access or alter the trusted native policy.
The names in the chooser sample do not define a renderer or implement themes.

For an actual settings-to-appearance binding, a theme mod can use a
[version 2 theme payload](../declarative-sdk.md#host-owned-theme-policy)
with one validated palette per author-defined `select` or `choice` value.
The setting's default selects the initial palette. The SDK mock and the
local preview manager resolve it from validated settings, not hardcoded
names. Try the [complete example](../../examples/theme-presets). This
binding is currently implemented for the eligible chrome theme capability;
other capabilities still require their own reviewed rendering/apply paths.

```sh
cargo run --locked -p bms-sdk -- settings-lint docs/mod-settings/examples/quiet-new-tab.settings.schema.json
```

The [authoring schema](mod-settings.schema.json) and
[sample](examples/quiet-new-tab.settings.schema.json) show all twelve control
types with the original unversioned form shape. Rust's `form_settings::validate_form_schema`
accepts bounded bytes, strictly rejects duplicate/unknown fields and invalid
types, validates the entire schema and defaults, and rejects missing or cyclic
boolean `showIf` dependencies. `FormSchema::document` provides the ordered
validated form with normalized defaults. Render labels/hints/options as text,
not HTML; never resolve the optional editor schema URL.

`normalize_preview_value` checks a single typed value against its validated
schema. `FormPreview` stores non-default overrides in memory, exposes effective
values and Changed markers, refuses edits under a disabled dependency chain
while retaining existing values, and supports individual/all resets. Failed
edits leave existing values intact. `MockHost::form_preview` creates this
form for a validated grouped bundle active in the synthetic host. The
[local store](../local-preview-manager.md) uses the same validator for saved
overrides and restores them by bundle digest.

## Localize a mod's settings

For grouped version 2 packages, add an optional `translations` array to
`settings.schema.json`. The [complete example](examples/localized.settings.schema.json)
provides translations for Portuguese (Portugal), Spanish and German.

```json
{
  "schemaVersion": 2,
  "groups": [
    {
      "label": "Appearance",
      "fields": [
        {
          "key": "theme",
          "type": "choice",
          "label": "Theme",
          "options": ["light", "dark"],
          "default": "light"
        }
      ]
    }
  ],
  "translations": [
    {
      "locale": "pt-PT",
      "groupLabels": ["Aparência"],
      "fields": [
        {
          "key": "theme",
          "label": "Tema",
          "optionLabels": ["Claro", "Escuro"]
        }
      ]
    }
  ]
}
```

The manager selects the catalog matching its active language. Supported tags
are `en-US`, `pt-PT`, `es` and `de`. Each locale may occur once. Omitted
catalogs and omitted translated properties fall back to the original
author-supplied text. Translation is optional for backwards compatibility.
Older SDK builds that do not recognize `translations` reject such bundles.

| Property | Purpose |
| --- | --- |
| `groupLabels` | Translated group names, in declaration order, with exactly one label per group. |
| `fields` | Translations keyed by an existing, unique setting `key`. |
| `label`, `hint`, `placeholder`, `unit` | Translate the corresponding declared text. |
| `optionLabels`, `presetLabels` | Display names in original option or preset order; lengths must match. |

The SDK refuses unknown properties, duplicate locales or keys, undeclared
fields, nulls, mismatched array lengths and out-of-bounds text. All catalogs
count toward the existing 64 KiB document limit. The strings are plain text,
not templates or HTML. Selecting **Escuro** still stores the canonical value
`dark`; a locale change never edits saved settings or grants permissions.

Validate your translated schema before packing it:

```sh
cargo run --locked -p bms-sdk -- settings-lint docs/mod-settings/examples/localized.settings.schema.json
```

Use the [package schema](../../schemas/settings.schema.json) for this versioned
contract. The original unversioned authoring schema does not support catalogs.

## Constraints and staged host integration

- Range values use a bounded decimal grid (up to six decimal places,
  magnitude at most one million). Number values use exact JSON integers within
  JavaScript's safe integer range. Defaults and preview values must be on a
  step; invalid inputs are not silently snapped. Positive steps are bounded
  by the span.
- Text patterns use Rust regex, compiled once per field with a 256 KiB compiled
  size/cache limit, nesting limit and at most 32 patterned fields per schema.
  A pattern must match the full value, including an empty default. All JSON
  documents use the existing 64 KiB SDK input bound. Labels, hints and
  single-line values refuse control characters; textarea supports line breaks
  and tabs.
- Select/choice and multi options must be distinct; list entries are trimmed
  and site names lowercased, with duplicate detection after normalization.
  Colors normalize to uppercase hex, and duplicate swatches are refused.
- Font declarations are supported; preview accepts only the default until a
  trusted host enumerates installed fonts and resolves fallback. Shortcut
  authoring checks canonical ordered Ctrl/Alt/Shift modifiers, supported
  key names and a baseline set of reserved Brave shortcuts. There is no
  shortcut registration or permission to use browser commands. The real
  accelerator table, consent and target ownership remain required.
- CSS textarea accepts only an empty value/default. Nonempty CSS requires a
  separately reviewed parser and resource policy; a regex blacklist is
  insufficient. Image defaults and preview values must be null until a
  trusted picker, validated media and mod-owned storage are available. No
  author or webview path is accepted. Match-theme state requires a trusted
  theme source and is not yet implemented.

## Next gates

The platform owns generated settings controls, validation, per-mod storage,
consent and capability enforcement. Authors define option names, default
values, appearance and behavior inside the capability-specific contracts.
No per-mod core allowlist or developer-supplied manager UI is needed.
Brave-profile settings, trusted host resources, general capability bindings,
reviewed sandboxed guest behavior and production application require
separate integration. Catalog acceptance and production installation
must revalidate the complete schema and all authorized values.
