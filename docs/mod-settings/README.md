# Grouped mod settings

A tab layout or host policy developer bundle can carry groups and twelve control types in
`settings.schema.json` with `"schemaVersion": 2`. Add the version to an
existing grouped authoring document and use the fixed schema path and
`settings.local` declaration in the manifest. The
[package schema](../../schemas/settings.schema.json) also accepts version 1
scalar values. Older SDKs reject version 2.

Host policy bundles (file chooser, toolbar, theme, commands, sidebar,
gestures, tab actions, auto-hide and split view) accept only grouped version 2, with their original capability and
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
local preview manager resolve it using the validated setting values. Try the [complete example](../../examples/theme-presets). The same
binding is available in the mock for every other host policy kind. Tab-strip packages can also bind a grouped integer
`number` field (bounds within 2–512, without `showIf`) via
`tabGroupPolicy.maxMembersSetting` in `layout.json` to configure the per-stack
tab limit in compatible native hosts. General native settings-aware
rendering/apply paths require separate review.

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
form for a validated grouped bundle active in the synthetic host. The local
preview manager uses the same validator for saved overrides and restores them
by bundle digest.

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
- For a select with `"source": "fonts"`, the manager lists the installed font
  family names (GDI on Windows, fontconfig on Linux) and checks every
  non-default selection against a fresh inventory before saving. The plain
  SDK mock and unsupported platforms still accept only the declared default.
  Prefer a default that exists on both systems; `bms lint` notes the ones
  that usually don't.
  Defaults must also be family names, not paths, vertical aliases, or empty
  names. Previously accepted path-shaped defaults must be replaced.
  Saved names are inert data; if a font disappears, the manager retains the
  setting and offers a replacement or reset. Native rendering and fallback
  resolution remain unqualified. Shortcut
  authoring checks canonical ordered Ctrl/Alt/Shift modifiers, supported
  key names and a baseline set of reserved Brave shortcuts. There is no
  shortcut registration or permission to use browser commands. The real
  accelerator table, consent and target ownership remain required.
- CSS textarea accepts an empty value or a bounded declaration list, saved
  as inert preview data. It does not render or apply styles. See the grammar
  below. Match-theme state requires a trusted theme source and is not yet
  implemented.
- An image field must declare a null default. The plain SDK setter cannot
  supply a path or resource reference. In the local manager, the native file
  picker accepts PNG, JPEG and still WebP up to the field's `maxMb` limit.
  The default is 5 MiB and the maximum is 20 MiB. The manager decodes images
  up to 4096 pixels per side and 4,194,304 pixels in total, then saves them as
  static RGBA PNGs without their original metadata or filenames. The unscoped
  local preview stores an opaque reference tied to the exact bundle and field. A
  reference alone grants no file access or rendering authority. Removed or
  replaced images become eligible for reviewed Storage cleanup. This is
  preview-only storage; no live Brave or guest image renderer is enabled.

### CSS preview declaration grammar

For a textarea with `"code": "css"`, enter declarations such as
`color: #123456; font-size: 14px; border-radius: 8px;`. Older SDK builds
that accept only empty CSS values reject this nonempty example.

| Property | Accepted values |
| --- | --- |
| `color`, `border-color` | Six-digit hex color |
| `background-color` | Six-digit hex color or `transparent` |
| `font-size`, `line-height` | Integer pixels, 8–96 or 8–160 respectively |
| `padding`, `margin`, `border-radius` | Integer pixels, 0–64 |
| `border-width` | Integer pixels, 0–8 |
| `font-weight` | `normal`, `bold`, or 100–900 in steps of 100 |
| `font-style` | `normal` or `italic` |
| `text-align` | `start`, `end`, `left`, `right`, or `center` |
| `border-style` | `none`, `solid`, `dashed`, or `dotted` |

Separate declarations with semicolons. A trailing semicolon is optional.
Use lowercase property names, explicit `px` units for lengths (unitless
zero is allowed for lengths with a zero minimum), and no duplicate
properties. The field's character limit still applies. The parser rejects
selectors, braces, at-rules, functions, comments, escapes, variables, and
any other property or value outside this grammar. It does not evaluate CSS
or accept URLs, scripts, or file references. Native rendering requires a
separately reviewed typed projection and eligible surface.

## Next gates

The platform owns generated settings controls, validation, per-mod storage,
consent and capability enforcement. Authors define option names, default
values, appearance and behavior inside the capability-specific contracts.
No per-mod core allowlist or developer-supplied manager UI is needed.
The local manager supports enrolled profile-scoped preview settings.
Actual Brave profile discovery and verified identity binding, trusted host
resources, general capability bindings,
reviewed sandboxed guest behavior and production application require
separate integration. Catalog acceptance and production installation
must revalidate the complete schema and all authorized values.
