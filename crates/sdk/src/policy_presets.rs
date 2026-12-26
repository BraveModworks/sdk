//! Settings-bound policy alternatives, validated before any preview resolves them.
use crate::{form_settings::FormSchema, invalid, parse, SdkError};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One author-defined choice and its complete version 1 policy.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyPreset<P> {
    pub value: String,
    pub policy: P,
}

/// A complete, validated mapping. No host permission or activation authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyPresets<P> {
    setting: String,
    presets: Vec<PolicyPreset<P>>,
    default_index: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresetsInput<P> {
    schema_version: u32,
    setting: String,
    presets: Vec<PolicyPreset<P>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PolicyInput<P> {
    Static(P),
    Presets(PresetsInput<P>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PolicyDefinition<P> {
    Static(P),
    Presets(PolicyPresets<P>),
}

/// All explicit choice bindings share these cross-file validation rules.
/// No hidden dependencies, fonts, extra, missing or duplicate choices.
pub(crate) fn validate_binding<'a>(
    schema: Option<&FormSchema>,
    version: u32,
    setting: &str,
    values: impl Iterator<Item = &'a str>,
) -> Result<usize, SdkError> {
    let error = || invalid("policy presets must exactly match an unconditional choice setting");
    let schema = schema.ok_or_else(error)?;
    let options = schema.choice_options(setting).ok_or_else(error)?;
    let values: Vec<_> = values.collect();
    if version != 2 || schema.show_if(setting).is_some() || values.len() != options.len() {
        return Err(error());
    }
    let mut seen = BTreeSet::new();
    for value in &values {
        if !options.iter().any(|option| option == value) || !seen.insert(*value) {
            return Err(error());
        }
    }
    let default = schema
        .default_value(setting)
        .and_then(Value::as_str)
        .ok_or_else(error)?;
    values
        .iter()
        .position(|value| *value == default)
        .ok_or_else(error)
}

impl<P> PolicyPresets<P> {
    pub fn setting(&self) -> &str {
        &self.setting
    }

    pub fn presets(&self) -> &[PolicyPreset<P>] {
        &self.presets
    }

    pub fn default_policy(&self) -> &P {
        &self.presets[self.default_index].policy
    }

    pub fn policy(&self, value: &str) -> Option<&P> {
        self.presets
            .iter()
            .find(|p| p.value == value)
            .map(|p| &p.policy)
    }

    pub(crate) fn resolve(&self, overrides: &BTreeMap<String, Value>) -> Option<&P> {
        match overrides.get(self.setting()) {
            Some(value) => self.policy(value.as_str()?),
            None => Some(self.default_policy()),
        }
    }
}

impl<P: DeserializeOwned> PolicyDefinition<P> {
    pub(crate) fn parse(
        bytes: &[u8],
        name: &str,
        schema: Option<&FormSchema>,
        validate: impl Fn(P) -> Result<P, SdkError>,
    ) -> Result<Self, SdkError> {
        match parse(bytes, name)? {
            PolicyInput::Static(policy) => Ok(Self::Static(validate(policy)?)),
            PolicyInput::Presets(input) => {
                let default_index = validate_binding(
                    schema,
                    input.schema_version,
                    &input.setting,
                    input.presets.iter().map(|p| p.value.as_str()),
                )?;
                let presets = input
                    .presets
                    .into_iter()
                    .map(|preset| {
                        Ok(PolicyPreset {
                            value: preset.value,
                            policy: validate(preset.policy)?,
                        })
                    })
                    .collect::<Result<Vec<_>, SdkError>>()?;
                Ok(Self::Presets(PolicyPresets {
                    setting: input.setting,
                    presets,
                    default_index,
                }))
            }
        }
    }
}

impl<P> PolicyDefinition<P> {
    /// Fixed-policy consumers must fail closed for settings-bound packages.
    pub(crate) fn static_policy(&self) -> Option<&P> {
        match self {
            Self::Static(policy) => Some(policy),
            Self::Presets(_) => None,
        }
    }

    pub(crate) fn default_policy(&self) -> &P {
        match self {
            Self::Static(policy) => policy,
            Self::Presets(presets) => presets.default_policy(),
        }
    }

    pub(crate) fn presets(&self) -> Option<&PolicyPresets<P>> {
        match self {
            Self::Presets(presets) => Some(presets),
            Self::Static(_) => None,
        }
    }
}
