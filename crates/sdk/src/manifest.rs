//! Strict package identity, capability and payload consistency checks.
use super::settings::{validate_settings, ValidatedSettings};
use super::{
    identifier, invalid, parse, CommandPolicy, FileChooserPolicy, ModEntry, PayloadKind, SdkError,
    SidebarPolicy, ThemeClaim, ToolbarPolicy, ValidatedMod, SDK_VERSION,
};
use semver::Version;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    id: String,
    name: String,
    version: String,
    sdk: String,
    entry: Entry,
    capabilities: Vec<String>,
    slots: Vec<Slot>,
    #[serde(default, deserialize_with = "present_string")]
    settings_schema: Option<String>,
    license: String,
}

fn present_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    kind: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    id: String,
    mode: String,
}

fn stable_version(value: &str) -> Result<Version, SdkError> {
    if value.len() > 40 {
        return Err(invalid("version is too long"));
    }
    let version = Version::parse(value).map_err(|_| invalid("expected stable semantic version"))?;
    if !version.pre.is_empty() || !version.build.is_empty() || version.to_string() != value {
        return Err(invalid("expected canonical stable semantic version"));
    }
    Ok(version)
}

fn sdk_compatible(range: &str) -> Result<(), SdkError> {
    if range.len() > 85 {
        return Err(invalid("SDK range is too long"));
    }
    // Explicit bounded stable ranges only: no wildcard, caret or unbounded grants.
    let (lower, upper) = range
        .split_once(' ')
        .ok_or_else(|| invalid("expected SDK range >=X.Y.Z <X.Y.Z"))?;
    let lower = stable_version(
        lower
            .strip_prefix(">=")
            .ok_or_else(|| invalid("missing SDK lower bound"))?,
    )?;
    let upper = stable_version(
        upper
            .strip_prefix('<')
            .ok_or_else(|| invalid("missing SDK upper bound"))?,
    )?;
    let current = stable_version(SDK_VERSION)?;
    if lower >= upper || current < lower || current >= upper {
        return Err(invalid("unsupported SDK version range"));
    }
    Ok(())
}

pub(super) fn validate_entry(
    manifest: &[u8],
    payload: &[u8],
    settings: Option<&[u8]>,
    kind: PayloadKind,
) -> Result<ValidatedMod, SdkError> {
    let (m, version) = validate_manifest(manifest, kind)?;
    if let Some((capability, slot)) = kind.host_capability() {
        return validate_host_policy(m, version, kind, capability, slot, payload, settings);
    }
    validate_tabs(m, version, payload, settings)
}

fn validate_manifest(manifest: &[u8], kind: PayloadKind) -> Result<(Manifest, Version), SdkError> {
    let m: Manifest = parse(manifest, "manifest.json")?;
    if m.schema_version != 1
        || m.id.len() > 128
        || m.id.split('.').count() < 3
        || !m.id.split('.').all(identifier)
        || m.name.trim() != m.name
        || m.name.is_empty()
        || m.name.len() > 96
        || m.name.chars().any(char::is_control)
    {
        return Err(invalid("invalid manifest schema, ID or name"));
    }
    let version = stable_version(&m.version)?;
    sdk_compatible(&m.sdk)?;
    // Metadata only. This is not license approval or signature verification.
    if m.license.is_empty()
        || m.license.len() > 64
        || !m
            .license
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    {
        return Err(invalid("expected a simple license identifier"));
    }
    if m.entry.kind != "declarative" || m.entry.path != kind.path() {
        return Err(invalid(
            "declarative entry and fixed payload path must match",
        ));
    }
    Ok((m, version))
}

fn validate_tabs(
    m: Manifest,
    version: Version,
    payload: &[u8],
    settings: Option<&[u8]>,
) -> Result<ValidatedMod, SdkError> {
    let capabilities: BTreeSet<_> = m.capabilities.iter().map(String::as_str).collect();
    let wants_settings = m.settings_schema.is_some();
    let mut expected: BTreeSet<_> = if wants_settings {
        ["ui.layout.tabs", "settings.local"].into_iter().collect()
    } else {
        ["ui.layout.tabs"].into_iter().collect()
    };
    let rows_declared = capabilities.contains("ui.layout.rows");
    if rows_declared {
        expected.insert("ui.layout.rows");
    }
    let tab_groups_declared = capabilities.contains(crate::tab_groups::CAPABILITY);
    if tab_groups_declared {
        expected.insert(crate::tab_groups::CAPABILITY);
    }
    if capabilities.len() != m.capabilities.len() || capabilities != expected {
        return Err(invalid("unknown, duplicate or mismatched capability"));
    }
    if m.slots.len() != 1 || m.slots[0].id != "tab-strip" || m.slots[0].mode != "exclusive" {
        return Err(invalid("only the exclusive tab-strip slot is supported"));
    }
    let settings = declared_settings(&m, settings)?;
    let payload: super::row_policy::LayoutPayload = parse(payload, "layout.json")?;
    let validated = payload.validate(rows_declared, tab_groups_declared)?;
    if let Some(key) = validated
        .tab_group_policy
        .as_ref()
        .and_then(|policy| policy.max_members_setting())
    {
        validate_max_members_setting(&settings, key)?;
    }
    Ok(ValidatedMod {
        id: m.id,
        name: m.name,
        capabilities: m.capabilities,
        version,
        entry: ModEntry::Tabs(validated.layout),
        settings,
        rows_declared,
        row_policy: validated.row_policy,
        tab_group_policy: validated.tab_group_policy,
    })
}

fn validate_max_members_setting(settings: &ValidatedSettings, key: &str) -> Result<(), SdkError> {
    let max_tabs = super::tab_groups::MAX_TABS;
    if let Some(schema) = settings.grouped.as_deref() {
        let Some((min, max)) = schema.integer_bounds(key) else {
            return Err(invalid(
                "maxMembersSetting must reference an integer number setting",
            ));
        };
        if schema.show_if(key).is_some() || min < 2 || max > max_tabs as i64 {
            return Err(invalid(
                "maxMembersSetting bounds must stay within 2..=512 and not use showIf",
            ));
        }
        return Ok(());
    }
    if let Some(super::Setting::Integer { min, max, .. }) = settings.scalar.get(key) {
        if *min >= 2 && *max <= max_tabs as i32 {
            return Ok(());
        }
    }
    Err(invalid(
        "maxMembersSetting must reference a bounded integer setting (2..=512)",
    ))
}

fn declared_settings(m: &Manifest, settings: Option<&[u8]>) -> Result<ValidatedSettings, SdkError> {
    match (m.settings_schema.as_deref(), settings) {
        (None, None) => Ok(ValidatedSettings::default()),
        (Some("settings.schema.json"), Some(bytes)) => validate_settings(bytes),
        _ => Err(invalid(
            "settings declaration and file must match the fixed schema path",
        )),
    }
}

fn validate_host_policy(
    m: Manifest,
    version: Version,
    kind: PayloadKind,
    capability: &str,
    slot: &str,
    payload: &[u8],
    settings: Option<&[u8]>,
) -> Result<ValidatedMod, SdkError> {
    let capabilities: BTreeSet<_> = m.capabilities.iter().map(String::as_str).collect();
    let mut expected = BTreeSet::from([capability]);
    if m.settings_schema.is_some() {
        expected.insert("settings.local");
    }
    if capabilities.len() != m.capabilities.len() || capabilities != expected {
        return Err(invalid("invalid host policy capability or settings"));
    }
    let [claim] = m.slots.as_slice() else {
        return Err(invalid("expected exactly one host policy slot"));
    };
    let shared_theme = kind == PayloadKind::Theme && m.settings_schema.is_none();
    let theme_claim = match (claim.id.as_str(), claim.mode.as_str()) {
        (id, "exclusive") if id == slot => ThemeClaim::Whole,
        ("chrome-theme.surface", "shared-v1") if shared_theme => ThemeClaim::Surface,
        ("chrome-theme.accent", "shared-v1") if shared_theme => ThemeClaim::Accent,
        _ => return Err(invalid("invalid host policy slot or settings")),
    };
    let settings = declared_settings(&m, settings)?;
    // Host-owned policies use the grouped preview schema only. The legacy
    // scalar guest broker remains exclusive to tab-layout entries.
    if m.settings_schema.is_some() && settings.grouped.is_none() {
        return Err(invalid(
            "host policy settings require grouped schema version 2",
        ));
    }
    let schema = settings.grouped.as_deref();
    let path = kind.path();
    use super::PolicyDefinition;
    let entry = match kind {
        PayloadKind::FileChooser => ModEntry::FileChooser(PolicyDefinition::parse(
            payload,
            path,
            schema,
            FileChooserPolicy::validate,
        )?),
        PayloadKind::Toolbar => ModEntry::Toolbar(PolicyDefinition::parse(
            payload,
            path,
            schema,
            ToolbarPolicy::validate,
        )?),
        PayloadKind::Theme => {
            ModEntry::Theme(super::ThemeDefinition::parse(payload, schema, theme_claim)?)
        }
        PayloadKind::Commands => ModEntry::Commands(PolicyDefinition::parse(
            payload,
            path,
            schema,
            CommandPolicy::validate,
        )?),
        PayloadKind::Sidebar => ModEntry::Sidebar(PolicyDefinition::parse(
            payload,
            path,
            schema,
            SidebarPolicy::validate,
        )?),
        PayloadKind::Tabs => return Err(invalid("expected host-owned policy")),
    };
    Ok(ValidatedMod {
        id: m.id,
        name: m.name,
        capabilities: m.capabilities,
        version,
        entry,
        settings,
        rows_declared: false,
        row_policy: None,
        tab_group_policy: None,
    })
}
