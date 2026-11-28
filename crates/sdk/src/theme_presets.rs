//! Versioned, author-owned palettes bound to one validated choice field.
use crate::{form_settings::FormSchema, invalid, parse, theme::ThemePolicy, SdkError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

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
    Static(ThemePolicy),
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

    fn validate(input: PresetsInput, schema: &FormSchema) -> Result<Self, SdkError> {
        let error = || invalid("theme presets must exactly match an unconditional choice setting");
        let options = schema.choice_options(&input.setting).ok_or_else(error)?;
        if input.schema_version != 2
            || schema.show_if(&input.setting).is_some()
            || input.presets.len() != options.len()
        {
            return Err(error());
        }
        let mut seen = BTreeSet::new();
        for preset in &input.presets {
            if !options.contains(&preset.value) || !seen.insert(&preset.value) {
                return Err(error());
            }
            preset.palette.validate()?;
        }
        let default = schema
            .default_value(&input.setting)
            .and_then(Value::as_str)
            .ok_or_else(error)?;
        let palette = input
            .presets
            .iter()
            .find(|p| p.value == default)
            .ok_or_else(error)?
            .palette;
        Ok(Self {
            setting: input.setting,
            presets: input.presets,
            default: palette,
        })
    }
}

impl ThemeDefinition {
    pub(crate) fn parse(bytes: &[u8], schema: Option<&FormSchema>) -> Result<Self, SdkError> {
        match parse(bytes, "theme.json")? {
            ThemeInput::Static(policy) => Ok(Self::Static(policy.validate()?)),
            ThemeInput::Presets(input) => Ok(Self::Presets(ThemePresets::validate(
                input,
                schema.ok_or_else(|| invalid("theme presets require grouped settings"))?,
            )?)),
        }
    }

    pub(crate) fn default_palette(&self) -> ThemePolicy {
        match self {
            Self::Static(policy) => *policy,
            Self::Presets(presets) => presets.default,
        }
    }
}
