//! Local author project creation. No installer, browser access, or signing.
use super::{
    github_repository::{is_canonical_package_id, ResolvedRepository},
    invalid, is_link, load_directory, validate_entry, PayloadKind, SdkError, ValidatedMod,
    MAX_JSON,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path},
    str::FromStr,
};

/// Fixed SDK-supported entry kinds. A blank project cannot be packed until it
/// has a validated capability and fixed payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectKind {
    TabStrip,
    Toolbar,
    Theme,
    Commands,
    Sidebar,
    FileChooser,
    Gestures,
    TabActions,
    AutoHide,
    SplitView,
}

impl ProjectKind {
    pub const ALL: [Self; 10] = [
        Self::TabStrip,
        Self::Toolbar,
        Self::Theme,
        Self::Commands,
        Self::Sidebar,
        Self::FileChooser,
        Self::Gestures,
        Self::TabActions,
        Self::AutoHide,
        Self::SplitView,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TabStrip => "tab-strip",
            Self::Toolbar => "toolbar",
            Self::Theme => "theme",
            Self::Commands => "commands",
            Self::Sidebar => "sidebar",
            Self::FileChooser => "file-chooser",
            Self::Gestures => "gestures",
            Self::TabActions => "tab-actions",
            Self::AutoHide => "auto-hide",
            Self::SplitView => "split-view",
        }
    }

    const fn entry(self) -> PayloadKind {
        match self {
            Self::TabStrip => PayloadKind::Tabs,
            Self::Toolbar => PayloadKind::Toolbar,
            Self::Theme => PayloadKind::Theme,
            Self::Commands => PayloadKind::Commands,
            Self::Sidebar => PayloadKind::Sidebar,
            Self::FileChooser => PayloadKind::FileChooser,
            Self::Gestures => PayloadKind::Gestures,
            Self::TabActions => PayloadKind::TabActions,
            Self::AutoHide => PayloadKind::AutoHide,
            Self::SplitView => PayloadKind::SplitView,
        }
    }

    fn payload(self) -> Value {
        match self {
            Self::TabStrip => json!({"tabHeightPx": 40, "tabGapPx": 4}),
            Self::Toolbar => json!({
                "schemaVersion": 1, "buttonGapPx": 4, "horizontalPaddingPx": 8
            }),
            Self::Theme => json!({
                "schemaVersion": 1,
                "surface": "#20242A", "foreground": "#FFFFFF",
                "accent": "#FFD166", "accentForeground": "#20242A"
            }),
            Self::Commands => json!({
                "schemaVersion": 1,
                "buttons": [{"action": "zoomIn", "placement": "toolbar"}]
            }),
            Self::Sidebar => json!({
                "schemaVersion": 1, "side": "right", "widthPx": 320,
                "blocks": [{"type": "heading", "text": "Your panel"}]
            }),
            Self::FileChooser => json!({
                "schemaVersion": 1,
                "showRecentDownloads": true,
                "offerClipboardImages": false, "offerCopiedFiles": false,
                "maxRecentSuggestions": 8
            }),
            Self::Gestures => json!({
                "schemaVersion": 1, "minStrokePx": 30,
                "strokes": [
                    {"path": ["left"], "action": "goBack"},
                    {"path": ["right"], "action": "goForward"}
                ]
            }),
            Self::TabActions => json!({
                "schemaVersion": 1,
                "doubleClick": {"action": "closeTab", "includePinned": false}
            }),
            Self::AutoHide => json!({
                "schemaVersion": 1, "regions": ["bookmarkBar"],
                "revealZonePx": 4, "revealDelayMs": 100, "hideDelayMs": 600
            }),
            Self::SplitView => json!({
                "schemaVersion": 1, "layout": "columns", "maxTabs": 3, "gapPx": 4,
                "minTileWidthPx": 320, "minTileHeightPx": 200, "swapByDrag": true
            }),
        }
    }

    /// Validate in-memory package files of this kind. Paths, code and native
    /// access are never accepted.
    pub fn validate(
        self,
        manifest: &[u8],
        payload: &[u8],
        settings: Option<&[u8]>,
    ) -> Result<ValidatedMod, SdkError> {
        validate_entry(manifest, payload, settings, self.entry())
    }
}

impl FromStr for ProjectKind {
    type Err = SdkError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or_else(|| invalid("unsupported author project template"))
    }
}

/// Repository-derived identity and author license declaration, not a catalog approval.
/// No path, arbitrary capability, executable source or signing key is accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSpec {
    pub kind: ProjectKind,
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
}

impl ProjectSpec {
    /// Build author metadata from a public repository resolved by the SDK.
    pub fn for_repository(
        kind: ProjectKind,
        repository: &ResolvedRepository,
        name: String,
        version: String,
        license: String,
    ) -> Self {
        Self {
            kind,
            id: repository.package_id(),
            name,
            version,
            license,
        }
    }
}

fn json_bytes(value: &Value) -> Result<Vec<u8>, SdkError> {
    let mut bytes =
        serde_json::to_vec_pretty(value).map_err(|_| invalid("cannot serialize starter JSON"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn starter(spec: &ProjectSpec) -> Result<(Vec<u8>, Vec<u8>), SdkError> {
    if !is_canonical_package_id(&spec.id) {
        return Err(invalid(
            "new projects require a canonical GitHub repository ID",
        ));
    }
    // Bound the serialization input; the existing manifest validator applies
    // the authoritative, narrower per-field and cross-file rules.
    if [&spec.id, &spec.name, &spec.version, &spec.license]
        .iter()
        .any(|field| field.len() > MAX_JSON)
    {
        return Err(invalid("author project metadata exceeds size bound"));
    }
    let entry = spec.kind.entry();
    let (capability, slot) = entry
        .host_capability()
        .unwrap_or(("ui.layout.tabs", "tab-strip"));
    let manifest = json_bytes(&json!({
        "schemaVersion": 1,
        "id": &spec.id,
        "name": &spec.name,
        "version": &spec.version,
        "sdk": ">=0.1.0 <0.2.0",
        "entry": {"kind": "declarative", "path": entry.path()},
        "capabilities": [capability],
        "slots": [{"id": slot, "mode": "exclusive"}],
        "license": &spec.license
    }))?;
    let payload = json_bytes(&spec.kind.payload())?;
    validate_entry(&manifest, &payload, None, entry)?;
    Ok((manifest, payload))
}

fn validate_destination(root: &Path) -> Result<(), SdkError> {
    if !root.is_absolute()
        || root.file_name().is_none()
        || root
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(invalid("expected an absolute new project directory"));
    }
    let parent = root
        .parent()
        .ok_or_else(|| invalid("missing project parent"))?;
    for ancestor in parent.ancestors() {
        let metadata =
            fs::symlink_metadata(ancestor).map_err(|_| invalid("cannot inspect project parent"))?;
        if !metadata.is_dir() || is_link(&metadata) {
            return Err(invalid("project parent must be a regular directory"));
        }
    }
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), SdkError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| invalid("cannot create starter file; existing files are not overwritten"))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| invalid("cannot finish starter file; incomplete project must not be used"))
}

/// Create a new, explicitly chosen local author directory. Validate the whole
/// starter before creating anything. Never overwrite or recursively remove
/// existing data. On I/O failure leave the partial directory for inspection;
/// the manifest is written last. This is local author tooling, not a hostile
/// concurrent filesystem boundary. The trusted host chooses the destination.
/// Resolve the public repository and use `ProjectSpec::for_repository` for new
/// authoring. Pre-resolved IDs are accepted for offline callers and synthetic
/// tests; the ID is checked for canonical syntax, not repository ownership.
pub fn create_project(root: &Path, spec: &ProjectSpec) -> Result<ValidatedMod, SdkError> {
    let (manifest, payload) = starter(spec)?;
    validate_destination(root)?;
    fs::create_dir(root).map_err(|_| {
        invalid("cannot create new project directory; existing directories are not overwritten")
    })?;
    write_new(&root.join(spec.kind.entry().path()), &payload)?;
    write_new(&root.join("manifest.json"), &manifest)?;
    load_directory(root)
}
