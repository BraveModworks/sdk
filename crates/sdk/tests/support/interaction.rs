//! Shared helpers for gesture, tab action, auto-hide and split view tests.
use bms_sdk::{load_directory, project::ProjectKind, replay_fixture, ValidatedMod};
use serde_json::Value;
use std::{fs, path::PathBuf};

pub struct Example {
    pub folder: &'static str,
    pub kind: ProjectKind,
}

impl Example {
    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
    }

    fn json(path: PathBuf) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    pub fn package(&self) -> ValidatedMod {
        load_directory(&Self::root().join(self.folder)).unwrap()
    }

    pub fn policy(&self) -> Value {
        let file = format!("{}.json", self.kind.as_str());
        Self::json(Self::root().join(self.folder).join(file))
    }

    pub fn accepts(&self, policy: &Value) -> bool {
        let manifest = fs::read(Self::root().join(self.folder).join("manifest.json")).unwrap();
        self.kind
            .validate(&manifest, policy.to_string().as_bytes(), None)
            .is_ok()
    }

    /// Each edit replaces one value, addressed by JSON pointer. Every edited
    /// policy must be rejected.
    pub fn assert_rejects(&self, edits: &[(&str, Value)]) {
        for (pointer, value) in edits {
            let mut policy = self.policy();
            let (parent, key) = pointer.rsplit_once('/').unwrap();
            policy.pointer_mut(parent).unwrap()[key] = value.clone();
            assert!(!self.accepts(&policy), "{pointer} = {value}");
        }
    }

    /// The reviewed fixture passes, and changing any expected value fails.
    pub fn assert_fixture_is_strict(&self, expected_field: &str) {
        let package = self.package();
        let path = Self::root()
            .join("fixtures")
            .join(format!("{}.json", self.folder));
        let fixture = Self::json(path);
        let replay = |fixture: &Value| replay_fixture(&package, fixture.to_string().as_bytes());
        replay(&fixture).unwrap();
        let mut checked = 0;
        for (index, step) in fixture["steps"].as_array().unwrap().iter().enumerate() {
            let Some(value) = step.get(expected_field) else {
                continue;
            };
            let mut changed = fixture.clone();
            changed["steps"][index][expected_field] = match value {
                Value::Bool(value) => Value::Bool(!value),
                Value::Null => other_value(&fixture, expected_field),
                _ => Value::Null,
            };
            assert!(replay(&changed).is_err(), "step {index}");
            changed["steps"][index]
                .as_object_mut()
                .unwrap()
                .remove(expected_field);
            assert!(replay(&changed).is_err(), "step {index} without a result");
            checked += 1;
        }
        assert!(checked > 0, "no step declares {expected_field}");
    }
}

fn other_value(fixture: &Value, field: &str) -> Value {
    fixture["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|step| step.get(field))
        .find(|value| !value.is_null())
        .cloned()
        .unwrap()
}
