//! Host-supplied font family names, never paths or resource handles.
use super::values::text_ok;
use std::collections::BTreeSet;

pub const MAX_FONT_FAMILIES: usize = 2048;

#[derive(Debug, Default)]
pub struct FontInventory(BTreeSet<String>);

pub(super) fn valid_name(name: &str) -> bool {
    text_ok(name, 1, 120, false)
        && name.trim() == name
        && !name.starts_with('@')
        && !matches!(name, "." | "..")
        && name.chars().all(|c| {
            c.is_alphanumeric()
                || c.is_whitespace()
                || matches!(c, '-' | '_' | '.' | '\'' | '(' | ')' | '&' | '+')
        })
}

impl FontInventory {
    /// Only trusted native host code may supply this list. It is not parsed
    /// from package metadata or a request from a mod.
    pub fn from_host(names: impl IntoIterator<Item = String>) -> Self {
        let mut inventory = BTreeSet::new();
        for name in names {
            if valid_name(&name) {
                inventory.insert(name);
                if inventory.len() > MAX_FONT_FAMILIES {
                    return Self::default();
                }
            }
        }
        Self(inventory)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_settings::{validate_form_schema, FormPreview};
    use serde_json::json;

    #[test]
    fn font_inventory_filters_paths_and_bounds_unique_names() {
        let inventory = FontInventory::from_host(
            [
                "Example Sans",
                "Example Sans",
                "@Vertical",
                "C:/font.ttf",
                "../font.ttf",
                ".",
                "..",
                "Fake; CSS",
                "",
            ]
            .map(str::to_owned),
        );
        assert_eq!(inventory.names().collect::<Vec<_>>(), ["Example Sans"]);
        let overflowing =
            FontInventory::from_host((0..=MAX_FONT_FAMILIES).map(|i| format!("Font {i}")));
        assert_eq!(overflowing.names().count(), 0);
    }

    #[test]
    fn author_font_defaults_are_family_names_not_paths() {
        for name in ["C:/font.ttf", "../font.ttf", ".", "..", "@Vertical", " "] {
            let schema = json!({"schemaVersion": 2, "groups": [{"label": "Look", "fields": [
                {"key": "font", "type": "select", "label": "Font", "source": "fonts", "default": name}
            ]}]});
            assert!(validate_form_schema(&serde_json::to_vec(&schema).unwrap()).is_err());
        }
    }

    #[test]
    fn only_host_inventory_can_select_new_fonts_but_missing_saved_names_survive() {
        let schema = validate_form_schema(
            br#"{"schemaVersion":2,"groups":[{"label":"Look","fields":[
            {"key":"font","type":"select","label":"Font","source":"fonts","default":"Inter"}
        ]}]}"#,
        )
        .unwrap();
        let inventory = FontInventory::from_host(["Example Sans".to_owned()]);
        let mut form = FormPreview::new(&schema);
        let selected = json!("Example Sans");
        assert!(form.set("font", &selected).is_err());
        assert!(form
            .set_font("font", &json!("Missing"), &inventory)
            .is_err());
        form.set_font("font", &selected, &inventory).unwrap();
        let saved = form.into_overrides();
        let mut restored =
            FormPreview::restore(&schema, saved.iter().map(|(k, v)| (k.as_str(), v))).unwrap();
        assert_eq!(restored.value("font"), Some(&selected));
        assert!(restored
            .set_font("font", &selected, &FontInventory::default())
            .is_err());
        assert!(FormPreview::restore(&schema, [("font", &json!("../font.ttf"))]).is_err());
        restored.reset("font").unwrap();
        assert_eq!(restored.value("font"), Some(&json!("Inter")));
    }
}
