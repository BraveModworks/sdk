//! Validates optional, presentation-only catalogs for grouped settings v2.
//! Catalogs never change a field key, option value, default or host permission.
use super::{
    values::text_ok,
    wire::{present, FieldInput, GroupInput, Kind},
};
use crate::{invalid, SdkError};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Locale {
    #[serde(rename = "en-US")]
    English,
    #[serde(rename = "pt-PT")]
    Portuguese,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "de")]
    German,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Catalog {
    locale: Locale,
    #[serde(default, deserialize_with = "present")]
    group_labels: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    fields: Option<Vec<FieldTranslation>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FieldTranslation {
    key: String,
    #[serde(default, deserialize_with = "present")]
    label: Option<String>,
    #[serde(default, deserialize_with = "present")]
    hint: Option<String>,
    #[serde(default, deserialize_with = "present")]
    placeholder: Option<String>,
    #[serde(default, deserialize_with = "present")]
    unit: Option<String>,
    #[serde(default, deserialize_with = "present")]
    option_labels: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    preset_labels: Option<Vec<String>>,
}

fn labels_match(labels: &[String], expected: usize) -> bool {
    !labels.is_empty()
        && labels.len() == expected
        && labels.iter().all(|s| text_ok(s, 1, 120, false))
}

fn translated_text(value: Option<&str>, original: bool, min: usize, max: usize) -> bool {
    value.is_none_or(|s| original && text_ok(s, min, max, false))
}

fn valid_field(t: &FieldTranslation, field: &FieldInput) -> bool {
    let has_copy = t.label.is_some()
        || t.hint.is_some()
        || t.placeholder.is_some()
        || t.unit.is_some()
        || t.option_labels.is_some()
        || t.preset_labels.is_some();
    has_copy
        && translated_text(t.label.as_deref(), true, 1, 120)
        && translated_text(t.hint.as_deref(), field.hint.is_some(), 0, 240)
        && translated_text(
            t.placeholder.as_deref(),
            field.placeholder.is_some(),
            0,
            if field.kind == Kind::Textarea {
                240
            } else {
                120
            },
        )
        && translated_text(t.unit.as_deref(), field.unit.is_some(), 0, 8)
        && t.option_labels.as_ref().is_none_or(|labels| {
            field
                .options
                .as_ref()
                .is_some_and(|options| labels_match(labels, options.len()))
        })
        && t.preset_labels.as_ref().is_none_or(|labels| {
            field
                .presets
                .as_ref()
                .is_some_and(|presets| labels_match(labels, presets.len()))
        })
}

pub(super) fn validate(catalogs: &[Catalog], groups: &[GroupInput]) -> Result<(), SdkError> {
    if !(1..=4).contains(&catalogs.len()) {
        return Err(invalid("invalid settings translation catalog count"));
    }
    let fields: BTreeMap<_, _> = groups
        .iter()
        .flat_map(|g| &g.fields)
        .map(|field| (field.key.as_str(), field))
        .collect();
    let mut locales = BTreeSet::new();
    for catalog in catalogs {
        if !locales.insert(catalog.locale)
            || catalog
                .group_labels
                .as_ref()
                .is_some_and(|labels| !labels_match(labels, groups.len()))
            || catalog.fields.as_ref().is_some_and(Vec::is_empty)
            || (catalog.group_labels.is_none() && catalog.fields.is_none())
        {
            return Err(invalid("invalid or duplicate settings translation catalog"));
        }
        let mut translated = BTreeSet::new();
        for translation in catalog.fields.as_deref().unwrap_or_default() {
            let Some(field) = fields.get(translation.key.as_str()) else {
                return Err(invalid("unknown settings translation field"));
            };
            if !translated.insert(translation.key.as_str()) || !valid_field(translation, field) {
                return Err(invalid("invalid or duplicate settings field translation"));
            }
        }
    }
    Ok(())
}
