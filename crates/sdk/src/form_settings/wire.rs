//! Strict wire shape for the grouped authoring contract.
use serde::{Deserialize, Deserializer};
use serde_json::{Number, Value};

pub(super) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SchemaInput {
    #[serde(rename = "$schema", default, deserialize_with = "present")]
    pub schema: Option<String>,
    #[serde(rename = "schemaVersion", default, deserialize_with = "present")]
    pub schema_version: Option<u32>,
    pub groups: Vec<GroupInput>,
    #[serde(default, deserialize_with = "present")]
    pub translations: Option<Vec<super::translations::Catalog>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroupInput {
    pub label: String,
    pub fields: Vec<FieldInput>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Boolean,
    Range,
    Number,
    Select,
    Choice,
    Multi,
    Text,
    Textarea,
    Color,
    Shortcut,
    List,
    Image,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum ListItem {
    Site,
    Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NamedPreset {
    pub label: String,
    pub value: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Preset {
    Hex(String),
    Named(NamedPreset),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FieldInput {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub default: Value,
    #[serde(default, deserialize_with = "present")]
    pub hint: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub show_if: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub min: Option<Number>,
    #[serde(default, deserialize_with = "present")]
    pub max: Option<Number>,
    #[serde(default, deserialize_with = "present")]
    pub step: Option<Number>,
    #[serde(default, deserialize_with = "present")]
    pub unit: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub options: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    pub source: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub min_pick: Option<usize>,
    #[serde(default, deserialize_with = "present")]
    pub placeholder: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub pattern: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub code: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub presets: Option<Vec<Preset>>,
    #[serde(default, deserialize_with = "present")]
    pub allow_theme: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub item: Option<ListItem>,
    #[serde(default, deserialize_with = "present")]
    pub max_items: Option<usize>,
    #[serde(default, deserialize_with = "present")]
    pub max_mb: Option<f64>,
}

impl FieldInput {
    /// Reject recognized properties that belong to another control type.
    pub fn valid_properties(&self) -> bool {
        let allowed: &[&str] = match self.kind {
            Kind::Boolean | Kind::Shortcut => &[],
            Kind::Range | Kind::Number => &["min", "max", "step", "unit"],
            Kind::Select => &["options", "source"],
            Kind::Choice => &["options"],
            Kind::Multi => &["options", "minPick"],
            Kind::Text => &["max", "placeholder", "pattern"],
            Kind::Textarea => &["max", "placeholder", "code"],
            Kind::Color => &["presets", "allowTheme"],
            Kind::List => &["item", "maxItems", "placeholder"],
            Kind::Image => &["maxMb"],
        };
        [
            ("min", self.min.is_some()),
            ("max", self.max.is_some()),
            ("step", self.step.is_some()),
            ("unit", self.unit.is_some()),
            ("options", self.options.is_some()),
            ("source", self.source.is_some()),
            ("minPick", self.min_pick.is_some()),
            ("placeholder", self.placeholder.is_some()),
            ("pattern", self.pattern.is_some()),
            ("code", self.code.is_some()),
            ("presets", self.presets.is_some()),
            ("allowTheme", self.allow_theme.is_some()),
            ("item", self.item.is_some()),
            ("maxItems", self.max_items.is_some()),
            ("maxMb", self.max_mb.is_some()),
        ]
        .into_iter()
        .all(|(name, present)| !present || allowed.contains(&name))
    }
}
