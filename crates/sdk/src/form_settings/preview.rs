//! In-memory, schema-bound form state for an offline preview.
use super::{FontInventory, FormSchema};
use crate::{invalid, SdkError};
use serde_json::Value;
use std::collections::BTreeMap;

/// Stores only non-default overrides. Persistence and profile ownership belong
/// to the manager; this type never reads or writes disk or opens Brave.
pub struct FormPreview<'a> {
    schema: &'a FormSchema,
    overrides: BTreeMap<String, Value>,
}

impl<'a> FormPreview<'a> {
    pub fn new(schema: &'a FormSchema) -> Self {
        Self {
            schema,
            overrides: BTreeMap::new(),
        }
    }

    /// Restore normalized, non-default values from trusted-host storage.
    /// A saved value may precede a later edit that disabled its dependency.
    /// Font names are inert here; an actual renderer must resolve them again.
    pub fn restore<'value>(
        schema: &'a FormSchema,
        overrides: impl IntoIterator<Item = (&'value str, &'value Value)>,
    ) -> Result<Self, SdkError> {
        let mut preview = Self::new(schema);
        for (key, value) in overrides {
            let normalized = schema.normalize_stored_value(key, value)?;
            if normalized != *value
                || schema.default_value(key) == Some(value)
                || preview
                    .overrides
                    .insert(key.to_owned(), normalized)
                    .is_some()
            {
                return Err(invalid("invalid saved form setting"));
            }
        }
        Ok(preview)
    }

    pub fn into_overrides(self) -> BTreeMap<String, Value> {
        self.overrides
    }

    pub fn value(&self, key: &str) -> Option<&Value> {
        self.overrides
            .get(key)
            .or_else(|| self.schema.default_value(key))
    }

    pub fn is_changed(&self, key: &str) -> bool {
        self.overrides.contains_key(key)
    }

    pub fn is_editable(&self, key: &str) -> Result<bool, SdkError> {
        if self.schema.default_value(key).is_none() {
            return Err(invalid("unknown form setting"));
        }
        // The schema has already checked that all links are boolean and acyclic.
        let mut dependency = self.schema.show_if(key);
        while let Some(target) = dependency {
            if self.value(target).and_then(Value::as_bool) != Some(true) {
                return Ok(false);
            }
            dependency = self.schema.show_if(target);
        }
        Ok(true)
    }

    pub fn set(&mut self, key: &str, value: &Value) -> Result<(), SdkError> {
        self.set_normalized(key, self.schema.normalize_preview_value(key, value)?)
    }

    /// A trusted host supplies the inventory, never an author or a webview.
    pub fn set_font(
        &mut self,
        key: &str,
        value: &Value,
        fonts: &FontInventory,
    ) -> Result<(), SdkError> {
        if !self.schema.is_font_setting(key) {
            return Err(invalid("not a font setting"));
        }
        self.set_normalized(
            key,
            self.schema
                .normalize_preview_value_with_fonts(key, value, fonts)?,
        )
    }

    /// Trusted host only: bind a stored image to a declared field. The host
    /// must verify ownership and contents before supplying this reference.
    pub fn set_image_reference(&mut self, key: &str, value: &Value) -> Result<(), SdkError> {
        if self.schema.image_max_bytes(key).is_none()
            || super::image_reference_digest(value).is_none()
        {
            return Err(invalid("not a valid stored image reference"));
        }
        self.set_normalized(key, value.clone())
    }

    fn set_normalized(&mut self, key: &str, normalized: Value) -> Result<(), SdkError> {
        if !self.is_editable(key)? {
            return Err(invalid("form setting is disabled by its dependency"));
        }
        if self.schema.default_value(key) == Some(&normalized) {
            self.overrides.remove(key);
        } else {
            self.overrides.insert(key.to_owned(), normalized);
        }
        Ok(())
    }

    pub fn reset(&mut self, key: &str) -> Result<(), SdkError> {
        if self.schema.default_value(key).is_none() {
            return Err(invalid("unknown form setting"));
        }
        self.overrides.remove(key);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }
}
