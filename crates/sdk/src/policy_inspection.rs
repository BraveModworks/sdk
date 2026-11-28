//! Read-only, digest-bound host policy inspection for developer previews.
//! Successful inspection must never be treated as native activation authority.
use bms_sdk::{inspect_file, policy_presets::PolicyPresets};
use serde::Serialize;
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

fn policy_value<P: Serialize>(
    fixed: Option<&P>,
    presets: Option<&PolicyPresets<P>>,
    wrong_kind: &str,
) -> Result<Value, String> {
    if let Some(presets) = presets {
        Ok(json!({"schemaVersion": 2, "setting": presets.setting(), "presets": presets.presets()}))
    } else {
        serde_json::to_value(fixed.ok_or(wrong_kind)?).map_err(|e| e.to_string())
    }
}
pub(crate) fn inspect(kind: Kind, path: &Path) -> Result<Value, String> {
    let (package, sha256) = inspect_file(path).map_err(|e| e.to_string())?;
    let policy = match kind {
        Kind::Chooser => policy_value(
            package.file_chooser().as_ref(),
            package.file_chooser_presets(),
            "not a file chooser bundle",
        )?,
        Kind::Toolbar => policy_value(
            package.toolbar().as_ref(),
            package.toolbar_presets(),
            "not a toolbar bundle",
        )?,
        Kind::Theme => {
            if let Some(presets) = package.theme_presets() {
                json!({"schemaVersion": 2, "setting": presets.setting(), "presets": presets.presets()})
            } else {
                serde_json::to_value(package.theme().ok_or("not a theme bundle")?)
                    .map_err(|e| e.to_string())?
            }
        }
        Kind::Commands => policy_value(
            package.commands(),
            package.commands_presets(),
            "not a command bundle",
        )?,
        Kind::Sidebar => policy_value(
            package.sidebar(),
            package.sidebar_presets(),
            "not a sidebar bundle",
        )?,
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
