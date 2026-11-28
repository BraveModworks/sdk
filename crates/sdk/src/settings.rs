//! Versioned, schema-validated package settings.
use super::{form_settings, identifier, invalid, parse, SdkError};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct ValidatedSettings {
    pub scalar: BTreeMap<String, Setting>,
    pub grouped: Option<Arc<form_settings::FormSchema>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaVersion {
    schema_version: u32,
}

pub(super) fn validate_settings(bytes: &[u8]) -> Result<ValidatedSettings, SdkError> {
    let version: SchemaVersion = parse(bytes, "settings.schema.json")?;
    match version.schema_version {
        1 => Ok(ValidatedSettings {
            scalar: validate_scalar_settings(bytes)?,
            grouped: None,
        }),
        form_settings::SCHEMA_VERSION => Ok(ValidatedSettings {
            scalar: BTreeMap::new(),
            grouped: Some(Arc::new(form_settings::validate_form_schema(bytes)?)),
        }),
        _ => Err(invalid("unsupported package settings schema")),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SettingsSchema {
    schema_version: u32,
    fields: Vec<Setting>,
}

/// One declared local setting. Read-only metadata for host UIs; not a grant.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Setting {
    Boolean {
        id: String,
        default: bool,
    },
    Integer {
        id: String,
        min: i32,
        max: i32,
        default: i32,
    },
}

fn validate_scalar_settings(bytes: &[u8]) -> Result<BTreeMap<String, Setting>, SdkError> {
    let schema: SettingsSchema = parse(bytes, "settings.schema.json")?;
    if schema.schema_version != 1 || schema.fields.is_empty() || schema.fields.len() > 32 {
        return Err(invalid("unsupported settings schema or field count"));
    }
    let mut fields = BTreeMap::new();
    for field in schema.fields {
        let id = match &field {
            Setting::Boolean { id, .. } => id,
            Setting::Integer {
                id,
                min,
                max,
                default,
            } => {
                if min > max
                    || !(-10_000..=10_000).contains(min)
                    || !(-10_000..=10_000).contains(max)
                    || !(*min..=*max).contains(default)
                {
                    return Err(invalid("invalid integer setting bounds or default"));
                }
                id
            }
        };
        if !identifier(id) || fields.insert(id.clone(), field).is_some() {
            return Err(invalid("invalid or duplicate setting ID"));
        }
    }
    Ok(fields)
}
