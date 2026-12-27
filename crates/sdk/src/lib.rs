//! Offline declarative SDK experiment. No browser access or activation authority.
use semver::Version;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File, Metadata},
    io::Read,
    path::Path,
};

pub mod actions;
pub mod auto_hide;
pub mod commands;
mod entry;
pub mod file_chooser;
pub mod form_settings;
pub mod gestures;
pub mod github_repository;
pub mod hooks;
mod host_policies;
mod manifest;
mod mock;
mod package;
mod platform;
pub mod policy_presets;
mod preview_policy;
pub mod project;
pub mod project_document;
mod replay;
mod settings;
pub mod sidebar;
pub mod theme;
pub mod theme_presets;
use auto_hide::AutoHidePolicy;
use commands::CommandPolicy;
use entry::PayloadKind;
use file_chooser::FileChooserPolicy;
use gestures::GesturePolicy;
use manifest::validate_entry;
use policy_presets::PolicyDefinition;
pub use settings::Setting;
use settings::ValidatedSettings;
use sidebar::SidebarPolicy;
use split_view::SplitViewPolicy;
use tab_actions::TabActionPolicy;
pub use theme::{compose_theme, ThemeClaim, ThemePolicy};
use theme_presets::ThemeDefinition;
pub mod row_layout;
pub mod row_policy;
pub mod rows;
pub mod split_view;
pub mod tab_actions;
pub mod tab_groups;
pub mod toolbar;
pub use mock::{MockHost, SettingValue};
pub use package::{inspect_file, pack_directory, verify_package, write_package};
pub use platform::Platform;
pub use preview_policy::PreviewPolicy;
pub use replay::replay_fixture;
use toolbar::ToolbarPolicy;

pub fn verify_file(path: &Path) -> Result<ValidatedMod, SdkError> {
    verify_package(&package::read_bundle(path)?)
}

pub fn replay_file(package: &ValidatedMod, path: &Path) -> Result<usize, SdkError> {
    replay_fixture(package, &read_bounded(path, MAX_JSON)?)
}

const MAX_JSON: usize = 64 * 1024;
const MAX_AUX: u64 = 64 * 1024;
const SDK_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkError(pub String);

impl fmt::Display for SdkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for SdkError {}

fn invalid(message: impl Into<String>) -> SdkError {
    SdkError(message.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Layout {
    pub tab_height_px: u16,
    pub tab_gap_px: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedMod {
    id: String,
    name: String,
    capabilities: Vec<String>,
    version: Version,
    entry: ModEntry,
    settings: ValidatedSettings,
    rows_declared: bool,
    row_policy: Option<row_policy::RowPolicy>,
    tab_group_policy: Option<tab_groups::TabGroupPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ModEntry {
    Tabs(Layout),
    FileChooser(PolicyDefinition<FileChooserPolicy>),
    Toolbar(PolicyDefinition<ToolbarPolicy>),
    Theme(ThemeDefinition),
    Commands(PolicyDefinition<CommandPolicy>),
    Sidebar(PolicyDefinition<SidebarPolicy>),
    Gestures(PolicyDefinition<GesturePolicy>),
    TabActions(PolicyDefinition<TabActionPolicy>),
    AutoHide(PolicyDefinition<AutoHidePolicy>),
    SplitView(PolicyDefinition<SplitViewPolicy>),
}
impl ValidatedMod {
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Display name from the validated manifest. Untrusted author text.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Declared capabilities as validated. Declarations, not user grants.
    pub fn capabilities(&self) -> &[String] {
        &self.capabilities
    }

    /// Declared settings ordered by ID. Read-only metadata for host UIs.
    pub fn settings(&self) -> impl Iterator<Item = &Setting> {
        self.settings.scalar.values()
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn layout(&self) -> Layout {
        match self.entry {
            ModEntry::Tabs(layout) => layout,
            _ => STOCK_LAYOUT,
        }
    }

    /// Only this entry kind may request a guest tab-layout session.
    pub fn has_tab_layout(&self) -> bool {
        matches!(self.entry, ModEntry::Tabs(_))
    }

    /// Whether the validated manifest declares scalar settings. The broker's
    /// existing SettingsLocal grant supports this format.
    pub fn has_settings(&self) -> bool {
        !self.settings.scalar.is_empty()
    }

    /// Grouped settings validated from the bundle's immutable schema bytes.
    /// Host resource selection and browser application require separate checks.
    pub fn form_settings(&self) -> Option<&form_settings::FormSchema> {
        self.settings.grouped.as_deref()
    }

    /// The manifest explicitly requests the experimental row capability.
    /// This is not a user grant or executable guest authorization.
    pub fn has_rows(&self) -> bool {
        self.rows_declared
    }

    /// Optional package-owned row policy. Declaration is not a grant.
    pub fn row_policy(&self) -> Option<&row_policy::RowPolicy> {
        self.row_policy.as_ref()
    }

    /// Optional declarative tab group policy. Hosts check grants separately.
    pub fn tab_group_policy(&self) -> Option<&tab_groups::TabGroupPolicy> {
        self.tab_group_policy.as_ref()
    }

    /// Resolve the effective per-stack tab cap (`2..=tab_groups::MAX_TABS`) from
    /// the declared tab-group policy and an optional validated setting override.
    pub fn resolve_tab_group_max_members(
        &self,
        override_value: Option<u16>,
    ) -> Result<u16, SdkError> {
        let policy = self
            .tab_group_policy()
            .ok_or_else(|| invalid("package has no tab group policy"))?;
        let Some(key) = policy.max_members_setting() else {
            if override_value.is_some() {
                return Err(invalid(
                    "tab group policy does not declare maxMembersSetting",
                ));
            }
            return Ok(policy.max_members() as u16);
        };
        if let Some(schema) = self.form_settings() {
            let value = match override_value {
                Some(limit) => {
                    schema.normalize_preview_value(key, &serde_json::Value::from(limit))?
                }
                None => schema
                    .default_value(key)
                    .cloned()
                    .ok_or_else(|| invalid("missing maxMembersSetting default"))?,
            };
            let parsed = value
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .filter(|&n| (2..=tab_groups::MAX_TABS).contains(&usize::from(n)))
                .ok_or_else(|| invalid("invalid resolved maxMembers value"))?;
            return Ok(parsed);
        }
        if let Some(Setting::Integer {
            min, max, default, ..
        }) = self.settings.scalar.get(key)
        {
            let candidate = override_value.map(i32::from).unwrap_or(*default);
            if (*min..=*max).contains(&candidate)
                && (2..=tab_groups::MAX_TABS as i32).contains(&candidate)
            {
                return Ok(candidate as u16);
            }
            return Err(invalid(
                "maxMembers override outside declared setting range",
            ));
        }
        Err(invalid("missing bound maxMembersSetting"))
    }
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8], name: &str) -> Result<T, SdkError> {
    if bytes.len() > MAX_JSON {
        return Err(invalid(format!("{name}: JSON exceeds 64 KiB")));
    }
    serde_json::from_slice(bytes)
        .map_err(|_| invalid(format!("{name}: invalid or unknown JSON fields")))
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 48
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !value.ends_with('-')
        && !value.contains("--")
}

/// Validate untrusted bytes without opening files or executing content.
pub fn validate(
    manifest: &[u8],
    layout: &[u8],
    settings: Option<&[u8]>,
) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, layout, settings, PayloadKind::Tabs)
}

/// Validate the fixed policy entry. No paths, code, or native access is accepted.
pub fn validate_file_chooser(manifest: &[u8], policy: &[u8]) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, policy, None, PayloadKind::FileChooser)
}

/// Validate host-owned toolbar spacing without granting native access.
pub fn validate_toolbar(manifest: &[u8], policy: &[u8]) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, policy, None, PayloadKind::Toolbar)
}

/// Validate an accessible host-owned palette without native access.
pub fn validate_theme(manifest: &[u8], policy: &[u8]) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, policy, None, PayloadKind::Theme)
}

/// Validate a bounded declaration of typed, host-owned buttons.
pub fn validate_commands(manifest: &[u8], policy: &[u8]) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, policy, None, PayloadKind::Commands)
}

/// Validate a bounded host-owned sidebar declaration.
pub fn validate_sidebar(manifest: &[u8], policy: &[u8]) -> Result<ValidatedMod, SdkError> {
    validate_entry(manifest, policy, None, PayloadKind::Sidebar)
}

fn is_link(metadata: &Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT also covers junctions.
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, SdkError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| invalid("missing package file"))?;
    if !metadata.is_file() || is_link(&metadata) || metadata.len() > limit as u64 {
        return Err(invalid("input must be a bounded regular file"));
    }
    let file = File::open(path).map_err(|_| invalid("cannot open package file"))?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("cannot read package file"))?;
    if bytes.len() > limit {
        return Err(invalid("input exceeds size limit"));
    }
    Ok(bytes)
}

/// Local author tooling only. Not a hostile concurrent filesystem or archive installer.
pub fn load_directory(root: &Path) -> Result<ValidatedMod, SdkError> {
    package::read_directory(root)?.validate()
}

fn directory_names(root: &Path) -> Result<BTreeSet<String>, SdkError> {
    let metadata = fs::symlink_metadata(root).map_err(|_| invalid("missing package directory"))?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Err(invalid("package root must be a regular directory"));
    }
    let mut names = BTreeSet::new();
    for item in fs::read_dir(root).map_err(|_| invalid("cannot read package directory"))? {
        let item = item.map_err(|_| invalid("cannot read package entry"))?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| invalid("invalid package filename"))?;
        if !(matches!(
            name.as_str(),
            "manifest.json" | "settings.schema.json" | "README.md" | "LICENSE"
        ) || PayloadKind::ALL.iter().any(|kind| kind.path() == name))
            || !names.insert(name)
        {
            return Err(invalid("undeclared or unsupported package entry"));
        }
        let metadata = fs::symlink_metadata(item.path())
            .map_err(|_| invalid("cannot inspect package entry"))?;
        if !metadata.is_file() || is_link(&metadata) || metadata.len() > MAX_AUX {
            return Err(invalid("package entries must be bounded regular files"));
        }
    }
    if !names.contains("manifest.json") {
        return Err(invalid("missing manifest.json"));
    }
    Ok(names)
}

pub const STOCK_LAYOUT: Layout = Layout {
    tab_height_px: 40,
    tab_gap_px: 4,
};
