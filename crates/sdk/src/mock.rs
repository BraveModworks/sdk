//! Deterministic offline lifecycle and scalar settings state.
use super::sidebar::{SidebarOpen, SidebarPolicy, SidebarSession};
use super::{
    invalid, settings::Setting, CommandPolicy, FileChooserPolicy, Layout, SdkError, ThemePolicy,
    ToolbarPolicy, ValidatedMod, STOCK_LAYOUT,
};
use crate::{auto_hide::AutoHideSession, form_settings::FormPreview};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

mod interactions;

/// A deterministic synthetic host. Validation never grants real browser access.
#[derive(Debug, Default)]
pub struct MockHost {
    active: Option<ValidatedMod>,
    values: BTreeMap<String, SettingValue>,
    form_values: BTreeMap<String, Value>,
    sidebar: Option<SidebarSession>,
    auto_hide: Option<AutoHideSession>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum SettingValue {
    Boolean(bool),
    Integer(i32),
}

impl MockHost {
    pub fn file_chooser(&self) -> Option<FileChooserPolicy> {
        let package = self.active.as_ref()?;
        match package.file_chooser_presets() {
            Some(presets) => presets.resolve(&self.form_values).copied(),
            None => package.file_chooser(),
        }
    }

    pub fn toolbar(&self) -> Option<ToolbarPolicy> {
        let package = self.active.as_ref()?;
        match package.toolbar_presets() {
            Some(presets) => presets.resolve(&self.form_values).copied(),
            None => package.toolbar(),
        }
    }

    pub fn theme(&self, private: bool, accessibility_override: bool) -> Option<ThemePolicy> {
        let package = self.active.as_ref()?;
        let palette = match package.theme_presets() {
            Some(presets) => presets.resolve(&self.form_values)?,
            None => package.theme()?,
        };
        palette.effective(private, accessibility_override)
    }

    pub fn commands(&self) -> Option<&CommandPolicy> {
        let package = self.active.as_ref()?;
        match package.commands_presets() {
            Some(presets) => presets.resolve(&self.form_values),
            None => package.commands(),
        }
    }

    pub fn sidebar(&self) -> Option<&SidebarPolicy> {
        let package = self.active.as_ref()?;
        match package.sidebar_presets() {
            Some(presets) => presets.resolve(&self.form_values),
            None => package.sidebar(),
        }
    }

    pub fn open_sidebar(&mut self, request: SidebarOpen) -> Result<(), SdkError> {
        if self.sidebar.is_some() {
            return Err(invalid("CONFLICT: mock sidebar already open"));
        }
        let policy = self
            .sidebar()
            .ok_or_else(|| invalid("MOD_DISABLED: no sidebar policy"))?;
        self.sidebar = Some(SidebarSession::open_policy(policy, request)?);
        Ok(())
    }

    pub fn visible_sidebar(&self, private: bool) -> Option<&SidebarPolicy> {
        self.sidebar
            .as_ref()
            .and_then(|panel| panel.visible_policy(private))
    }

    pub fn close_sidebar(&mut self) -> Result<(), SdkError> {
        let mut panel = self
            .sidebar
            .take()
            .ok_or_else(|| invalid("no open mock sidebar"))?;
        panel.close();
        Ok(())
    }

    /// All mock state derives from the active package and its settings.
    pub fn is_stock(&self) -> bool {
        self.active.is_none()
            && self.values.is_empty()
            && self.form_values.is_empty()
            && self.sidebar.is_none()
            && self.auto_hide.is_none()
    }

    pub fn layout(&self) -> Layout {
        self.active
            .as_ref()
            .map_or(STOCK_LAYOUT, ValidatedMod::layout)
    }

    pub fn enable(&mut self, package: ValidatedMod) -> Result<(), SdkError> {
        if self.active.is_some() {
            return Err(invalid("CONFLICT: mock host already has an active mod"));
        }
        self.values = package
            .settings
            .scalar
            .iter()
            .map(|(id, field)| {
                let value = match field {
                    Setting::Boolean { default, .. } => SettingValue::Boolean(*default),
                    Setting::Integer { default, .. } => SettingValue::Integer(*default),
                };
                (id.clone(), value)
            })
            .collect();
        self.active = Some(package);
        self.reset_auto_hide();
        Ok(())
    }

    pub fn disable(&mut self, id: &str) -> Result<(), SdkError> {
        if self.active.as_ref().map(ValidatedMod::id) != Some(id) {
            return Err(invalid("MOD_DISABLED: no matching active mod"));
        }
        self.active = None;
        self.values.clear();
        self.form_values.clear();
        self.auto_hide = None;
        if let Some(mut panel) = self.sidebar.take() {
            panel.close();
        }
        Ok(())
    }

    fn active_for(&self, id: &str) -> Result<&ValidatedMod, SdkError> {
        self.active
            .as_ref()
            .filter(|m| m.id() == id)
            .ok_or_else(|| invalid("MOD_DISABLED: no matching active mod"))
    }

    /// All scalar values for the named active mock bundle.
    pub fn scalar_settings(
        &self,
        mod_id: &str,
    ) -> Result<&BTreeMap<String, SettingValue>, SdkError> {
        self.active_for(mod_id)?;
        Ok(&self.values)
    }

    pub fn setting(&self, mod_id: &str, key: &str) -> Result<SettingValue, SdkError> {
        self.active_for(mod_id)?;
        self.values
            .get(key)
            .copied()
            .ok_or_else(|| invalid("INVALID_ARGUMENT: unknown setting"))
    }

    /// Creates an isolated form preview for this active bundle's grouped schema.
    pub fn form_preview(
        &self,
        mod_id: &str,
    ) -> Result<crate::form_settings::FormPreview<'_>, SdkError> {
        self.active_for(mod_id)?
            .form_settings()
            .map(crate::form_settings::FormPreview::new)
            .ok_or_else(|| invalid("INVALID_ARGUMENT: no grouped settings"))
    }

    /// Restore only normalized overrides for the currently active synthetic bundle.
    pub fn restore_form_settings(
        &mut self,
        mod_id: &str,
        overrides: &BTreeMap<String, Value>,
    ) -> Result<(), SdkError> {
        let schema = self
            .active_for(mod_id)?
            .form_settings()
            .ok_or_else(|| invalid("no grouped settings"))?;
        let preview = FormPreview::restore(schema, overrides.iter().map(|(k, v)| (k.as_str(), v)))?;
        self.replace_form_values(preview.into_overrides());
        Ok(())
    }

    /// Edit validated grouped values in the synthetic host only. None resets.
    pub fn edit_form_setting(
        &mut self,
        mod_id: &str,
        key: &str,
        value: Option<&Value>,
    ) -> Result<(), SdkError> {
        let schema = self
            .active_for(mod_id)?
            .form_settings()
            .ok_or_else(|| invalid("no grouped settings"))?;
        let mut preview = FormPreview::restore(
            schema,
            self.form_values.iter().map(|(k, v)| (k.as_str(), v)),
        )?;
        match value {
            Some(value) => preview.set(key, value)?,
            None => preview.reset(key)?,
        }
        self.replace_form_values(preview.into_overrides());
        Ok(())
    }

    // A changed form invalidates any open panel lifetime before the new
    // policy can be observed. Invalid and idempotent edits leave it intact.
    fn replace_form_values(&mut self, values: BTreeMap<String, Value>) {
        if self.form_values != values {
            if let Some(mut panel) = self.sidebar.take() {
                panel.close();
            }
            self.form_values = values;
            self.reset_auto_hide();
        }
    }

    pub fn set_setting(
        &mut self,
        mod_id: &str,
        key: &str,
        value: SettingValue,
    ) -> Result<(), SdkError> {
        let field = self
            .active_for(mod_id)?
            .settings
            .scalar
            .get(key)
            .ok_or_else(|| invalid("INVALID_ARGUMENT: unknown setting"))?;
        let valid = match (field, value) {
            (Setting::Boolean { .. }, SettingValue::Boolean(_)) => true,
            (Setting::Integer { min, max, .. }, SettingValue::Integer(v)) => {
                (*min..=*max).contains(&v)
            }
            _ => false,
        };
        if !valid {
            return Err(invalid("INVALID_ARGUMENT: wrong setting type or bounds"));
        }
        self.values.insert(key.to_owned(), value);
        Ok(())
    }
}
