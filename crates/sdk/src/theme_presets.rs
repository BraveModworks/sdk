//! Versioned, author-owned palettes bound to one validated choice field.
use crate::{
    form_settings::FormSchema, parse, policy_presets::validate_binding, theme::ThemePolicy,
    SdkError, ThemeClaim,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThemePreset {
    pub value: String,
    pub palette: ThemePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePresets {
    setting: String,
    presets: Vec<ThemePreset>,
    default: ThemePolicy,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresetsInput {
    schema_version: u32,
    setting: String,
    presets: Vec<ThemePreset>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ThemeInput {
    Static(ThemePolicy),
    Presets(PresetsInput),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ThemeDefinition {
    Static(ThemePolicy, ThemeClaim),
    Presets(ThemePresets),
}

impl ThemePresets {
    pub fn setting(&self) -> &str {
        &self.setting
    }

    pub fn presets(&self) -> &[ThemePreset] {
        &self.presets
    }

    pub fn palette(&self, value: &str) -> Option<ThemePolicy> {
        self.presets
            .iter()
            .find(|p| p.value == value)
            .map(|p| p.palette)
    }

    pub fn default_palette(&self) -> ThemePolicy {
        self.default
    }

    pub(crate) fn resolve(&self, overrides: &BTreeMap<String, Value>) -> Option<ThemePolicy> {
        match overrides.get(self.setting()) {
            Some(value) => self.palette(value.as_str()?),
            None => Some(self.default_palette()),
        }
    }

    fn validate(input: PresetsInput, schema: Option<&FormSchema>) -> Result<Self, SdkError> {
        let default_index = validate_binding(
            schema,
            input.schema_version,
            &input.setting,
            input.presets.iter().map(|p| p.value.as_str()),
        )?;
        for preset in &input.presets {
            preset.palette.validate()?;
        }
        let palette = input.presets[default_index].palette;
        Ok(Self {
            setting: input.setting,
            presets: input.presets,
            default: palette,
        })
    }
}

impl ThemeDefinition {
    pub(crate) fn default_palette(&self) -> ThemePolicy {
        match self {
            Self::Static(palette, _) => *palette,
            Self::Presets(presets) => presets.default_palette(),
        }
    }

    pub(crate) fn parse(
        bytes: &[u8],
        schema: Option<&FormSchema>,
        claim: ThemeClaim,
    ) -> Result<Self, SdkError> {
        match parse(bytes, "theme.json")? {
            ThemeInput::Static(policy) => Ok(Self::Static(policy.validate()?, claim)),
            ThemeInput::Presets(input) => Ok(Self::Presets(ThemePresets::validate(input, schema)?)),
        }
    }
}
