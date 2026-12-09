//! Grouped settings validation shared by authoring, bundles and the mock.
//!
//! Offline only: no activation, filesystem references, profile access, shortcut
//! registration, or permission grants.
mod css;
mod fonts;
mod images;
mod numeric;
mod preview;
mod rules;
mod translations;
mod values;
mod wire;

use crate::{invalid, parse, read_bounded, SdkError, MAX_JSON};
pub use fonts::{FontInventory, MAX_FONT_FAMILIES};
pub use images::image_reference_digest;
pub use preview::FormPreview;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use values::{text_ok, Rule};
use wire::{Kind, SchemaInput};

pub(super) const SCHEMA_VERSION: u32 = 2;
const MAX_PATTERN_FIELDS: usize = 32;

#[derive(Debug)]
struct ValidatedField {
    kind: Kind,
    rule: Rule,
    default: Value,
    show_if: Option<String>,
}

/// An immutable, structurally and semantically checked authoring schema.
#[derive(Debug)]
pub struct FormSchema {
    fields: BTreeMap<String, ValidatedField>,
    document: Value,
}

impl PartialEq for FormSchema {
    fn eq(&self, other: &Self) -> bool {
        self.document == other.document
    }
}

impl Eq for FormSchema {}

impl FormSchema {
    pub fn field_count(&self) -> usize {
        self.fields.len()
    }

    /// Ordered presentation metadata, with normalized defaults. Render strings
    /// as literal text and never fetch the optional editor schema URL.
    pub fn document(&self) -> &Value {
        &self.document
    }

    pub fn default_value(&self, key: &str) -> Option<&Value> {
        self.fields.get(key).map(|field| &field.default)
    }

    /// Validated defaults only, never persisted user settings or host grants.
    pub fn defaults(&self) -> BTreeMap<String, Value> {
        self.fields
            .iter()
            .map(|(key, field)| (key.clone(), field.default.clone()))
            .collect()
    }

    /// Explicit author-defined select/choice values, excluding host fonts.
    pub fn choice_options(&self, key: &str) -> Option<&[String]> {
        match &self.fields.get(key)?.rule {
            Rule::Options(options) => Some(options),
            _ => None,
        }
    }

    pub fn show_if(&self, key: &str) -> Option<&str> {
        self.fields.get(key)?.show_if.as_deref()
    }

    /// Inclusive bounds for an exact integer `number` setting.
    pub fn integer_bounds(&self, key: &str) -> Option<(i64, i64)> {
        match &self.fields.get(key)?.rule {
            Rule::Grid(grid) => grid.integer_bounds(),
            _ => None,
        }
    }

    /// Validate offline preview data without access to installed fonts.
    /// This never authorizes applying a value to Brave.
    pub fn normalize_preview_value(&self, key: &str, value: &Value) -> Result<Value, SdkError> {
        self.normalize_with_fonts(key, value, None)
    }

    pub fn is_font_setting(&self, key: &str) -> bool {
        self.fields
            .get(key)
            .is_some_and(|field| matches!(field.rule, Rule::Font))
    }

    /// Maximum source bytes for a declared image field. The host owns the
    /// picker and asset storage; author defaults must still be null.
    pub fn image_max_bytes(&self, key: &str) -> Option<usize> {
        match &self.fields.get(key)?.rule {
            Rule::Image { max_bytes } => Some(*max_bytes),
            _ => None,
        }
    }

    /// Accept a non-default font only if it appears in the host inventory.
    pub fn normalize_preview_value_with_fonts(
        &self,
        key: &str,
        value: &Value,
        fonts: &FontInventory,
    ) -> Result<Value, SdkError> {
        self.normalize_with_fonts(key, value, Some(fonts))
    }

    fn normalize_with_fonts(
        &self,
        key: &str,
        value: &Value,
        fonts: Option<&FontInventory>,
    ) -> Result<Value, SdkError> {
        if self.is_font_setting(key)
            && self.default_value(key) != Some(value)
            && !value
                .as_str()
                .is_some_and(|name| fonts.is_some_and(|f| f.contains(name)))
        {
            return Err(invalid("font selection requires trusted host inventory"));
        }
        if self.image_max_bytes(key).is_some() && !value.is_null() {
            return Err(invalid("image selection requires trusted host storage"));
        }
        self.normalize_stored_value(key, value)
    }

    // A saved name may outlive its installed font. Reopening inert settings
    // never grants access to a native font resource.
    fn normalize_stored_value(&self, key: &str, value: &Value) -> Result<Value, SdkError> {
        let field = self
            .fields
            .get(key)
            .ok_or_else(|| invalid("unknown form setting"))?;
        if matches!(field.rule, Rule::Font)
            && value != &field.default
            && !value.as_str().is_some_and(fonts::valid_name)
        {
            return Err(invalid("invalid stored font name"));
        }
        if matches!(field.rule, Rule::Image { .. }) && image_reference_digest(value).is_some() {
            return Ok(value.clone());
        }
        field
            .rule
            .normalize(value)
            .ok_or_else(|| invalid("invalid or unsupported preview setting value"))
    }
}

fn valid_key(key: &str) -> bool {
    (1..=40).contains(&key.len())
        && key.as_bytes()[0].is_ascii_lowercase()
        && key.bytes().all(|c| c.is_ascii_alphanumeric())
}

fn validate_dependencies(fields: &BTreeMap<String, ValidatedField>) -> Result<(), SdkError> {
    for (key, field) in fields {
        let mut seen = BTreeSet::from([key.as_str()]);
        let mut target = field.show_if.as_deref();
        while let Some(key) = target {
            let field = fields
                .get(key)
                .ok_or_else(|| invalid("unknown showIf target"))?;
            if field.kind != Kind::Boolean || !seen.insert(key) {
                return Err(invalid("showIf requires an acyclic boolean dependency"));
            }
            target = field.show_if.as_deref();
        }
    }
    Ok(())
}

/// Parse bounded, strict JSON from an untrusted author. Reject the whole form
/// on any invalid field or dependency; no partially validated schema escapes.
pub fn validate_form_schema(bytes: &[u8]) -> Result<FormSchema, SdkError> {
    let schema: SchemaInput = parse(bytes, "grouped settings schema")?;
    // $schema is an optional editor hint, never a URL to fetch.
    if schema.schema.is_some_and(|s| !text_ok(&s, 1, 1024, false))
        || schema
            .schema_version
            .is_some_and(|version| version != SCHEMA_VERSION)
        || !(1..=20).contains(&schema.groups.len())
    {
        return Err(invalid("invalid grouped settings schema"));
    }
    if let Some(catalogs) = &schema.translations {
        if schema.schema_version != Some(SCHEMA_VERSION) {
            return Err(invalid("settings translations require schema version 2"));
        }
        translations::validate(catalogs, &schema.groups)?;
    }
    let mut fields = BTreeMap::new();
    let mut patterns = 0;
    for group in schema.groups {
        if !text_ok(&group.label, 1, 120, false) || !(1..=50).contains(&group.fields.len()) {
            return Err(invalid("invalid settings group"));
        }
        for field in group.fields {
            if !valid_key(&field.key) || fields.contains_key(&field.key) {
                return Err(invalid("invalid or duplicate form setting key"));
            }
            if field.pattern.is_some() {
                patterns += 1;
                if patterns > MAX_PATTERN_FIELDS {
                    return Err(invalid("too many patterned settings"));
                }
            }
            let rule = rules::compile(&field)?;
            let default = rule
                .normalize(&field.default)
                .ok_or_else(|| invalid("invalid or unsupported form setting default"))?;
            fields.insert(
                field.key,
                ValidatedField {
                    kind: field.kind,
                    rule,
                    default,
                    show_if: field.show_if,
                },
            );
        }
    }
    validate_dependencies(&fields)?;
    // The strict typed pass above has already refused duplicate and unknown
    // properties. Preserve ordering and validated presentation metadata for UI.
    let mut document: Value = parse(bytes, "grouped settings schema")?;
    for group in document["groups"]
        .as_array_mut()
        .ok_or_else(|| invalid("invalid settings groups"))?
    {
        for field in group["fields"]
            .as_array_mut()
            .ok_or_else(|| invalid("invalid settings fields"))?
        {
            let key = field["key"]
                .as_str()
                .ok_or_else(|| invalid("invalid settings key"))?;
            let validated = fields
                .get(key)
                .ok_or_else(|| invalid("unknown form setting"))?;
            field["default"] = validated.default.clone();
        }
    }
    Ok(FormSchema { fields, document })
}

/// Local author tooling, using the existing bounded regular-file reader.
pub fn read_form_schema(path: &Path) -> Result<FormSchema, SdkError> {
    validate_form_schema(&read_bounded(path, MAX_JSON)?)
}
