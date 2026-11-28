//! Read-only, digest-bound host policy inspection for developer previews.
//! Successful inspection must never be treated as native activation authority.
use bms_sdk::inspect_file;
use serde_json::{json, Value};
use std::{ffi::OsStr, path::Path};

pub(crate) enum Kind {
    Chooser,
    Toolbar,
    Theme,
    Commands,
    Sidebar,
}

impl Kind {
    pub(crate) fn parse(command: &OsStr) -> Option<Self> {
        match command.to_str()? {
            "chooser-policy" => Some(Self::Chooser),
            "toolbar-policy" => Some(Self::Toolbar),
            "theme-policy" => Some(Self::Theme),
            "commands-policy" => Some(Self::Commands),
            "sidebar-policy" => Some(Self::Sidebar),
            _ => None,
        }
    }
}

pub(crate) fn inspect(kind: Kind, path: &Path) -> Result<Value, String> {
    let (package, sha256) = inspect_file(path).map_err(|e| e.to_string())?;
    let policy = match kind {
        Kind::Chooser => {
            let policy = package.file_chooser().ok_or("not a file chooser bundle")?;
            json!({
                "schemaVersion": policy.schema_version,
                "showRecentDownloads": policy.show_recent_downloads,
                "offerClipboardImages": policy.offer_clipboard_images,
                "offerCopiedFiles": policy.offer_copied_files,
                "maxRecentSuggestions": policy.max_recent_suggestions,
            })
        }
        Kind::Toolbar => {
            let policy = package.toolbar().ok_or("not a toolbar bundle")?;
            json!({
                "schemaVersion": policy.schema_version,
                "buttonGapPx": policy.button_gap_px,
                "horizontalPaddingPx": policy.horizontal_padding_px,
            })
        }
        Kind::Theme => {
            let policy = package.theme().ok_or("not a theme bundle")?;
            if let Some(presets) = package.theme_presets() {
                json!({"schemaVersion": 2, "setting": presets.setting(), "presets": presets.presets()})
            } else {
                serde_json::to_value(policy).map_err(|e| e.to_string())?
            }
        }
        Kind::Commands => serde_json::to_value(package.commands().ok_or("not a command bundle")?)
            .map_err(|e| e.to_string())?,
        Kind::Sidebar => serde_json::to_value(package.sidebar().ok_or("not a sidebar bundle")?)
            .map_err(|e| e.to_string())?,
    };
    let mut result = json!({
        "schema_version": 1,
        "id": package.id(),
        "version": package.version().to_string(),
        "sha256": sha256,
        "signature_verified": false,
        "activation_authorized": false,
        "policy": policy,
    });
    // Preserve the exact legacy output shape for packages without settings.
    // Defaults are schema-bound metadata, not native policy or user values.
    if let Some(form) = package.form_settings() {
        result["settings"] = json!({
            "schema": form.document(),
            "defaults": form.defaults(),
        });
    }
    Ok(result)
}
