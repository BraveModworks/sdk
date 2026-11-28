use bms_sdk::{load_directory, pack_directory, verify_package, MockHost, SettingValue};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MANIFEST: &[u8] = include_bytes!("../../../examples/compact-layout/manifest.json");
const LAYOUT: &[u8] = include_bytes!("../../../examples/compact-layout/layout.json");
const SCALAR: &[u8] = include_bytes!("../../../examples/compact-layout/settings.schema.json");
const GROUPED: &[u8] =
    include_bytes!("../../../docs/mod-settings/examples/quiet-new-tab.settings.schema.json");

struct Source(PathBuf);

impl Source {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "packaged-settings-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        for file in ["manifest.json", "layout.json", "settings.schema.json"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn project(root: &Path, schema: &[u8]) {
    fs::write(root.join("manifest.json"), MANIFEST).unwrap();
    fs::write(root.join("layout.json"), LAYOUT).unwrap();
    fs::write(root.join("settings.schema.json"), schema).unwrap();
}

#[test]
fn packages_versioned_grouped_settings_and_exercises_the_mock_host() {
    let directory = Source::new();
    let mut grouped: Value = serde_json::from_slice(GROUPED).unwrap();
    grouped["schemaVersion"] = json!(2);
    project(directory.path(), &serde_json::to_vec(&grouped).unwrap());
    let bundle = pack_directory(directory.path()).unwrap();
    let package = verify_package(&bundle).unwrap();
    assert_eq!(package, load_directory(directory.path()).unwrap());
    assert_eq!(bundle, pack_directory(directory.path()).unwrap());

    let id = package.id().to_owned();
    let schema = package.form_settings().unwrap();
    assert_eq!(schema.field_count(), 12);
    assert_eq!(schema.document()["schemaVersion"], 2);
    assert!(!package.has_settings());
    let mut mock = MockHost::default();
    mock.enable(package).unwrap();
    assert!(mock.form_preview("org.example.unrelated").is_err());
    let mut form = mock.form_preview(&id).unwrap();
    assert_eq!(form.value("showClock"), Some(&json!(true)));
    form.set("clockSize", &json!(88)).unwrap();
    form.set("showClock", &json!(false)).unwrap();
    assert!(form.set("clockSize", &json!(96)).is_err());
    assert_eq!(form.value("clockSize"), Some(&json!(88.0)));
    assert!(!form.is_editable("clockSize").unwrap());
}

#[test]
fn localized_settings_round_trip_through_bundle_and_mock() {
    let directory = Source::new();
    let bytes =
        include_bytes!("../../../docs/mod-settings/examples/localized.settings.schema.json");
    let original: Value = serde_json::from_slice(bytes).unwrap();
    project(directory.path(), bytes);
    let package = verify_package(&pack_directory(directory.path()).unwrap()).unwrap();
    assert_eq!(
        package.form_settings().unwrap().document()["translations"],
        original["translations"]
    );
    let id = package.id().to_owned();
    let mut mock = MockHost::default();
    mock.enable(package).unwrap();
    let mut form = mock.form_preview(&id).unwrap();
    assert!(form.set("theme", &json!("Escuro")).is_err());
    form.set("theme", &json!("dark")).unwrap();
    assert_eq!(form.value("theme"), Some(&json!("dark")));
}

#[test]
fn legacy_scalar_bundles_still_run_with_the_same_values() {
    let directory = Source::new();
    project(directory.path(), SCALAR);
    let bundle = pack_directory(directory.path()).unwrap();
    assert!(bundle.starts_with(b"BMSDEV01"));
    let package = verify_package(&bundle).unwrap();
    let id = package.id().to_owned();
    assert!(package.has_settings());
    assert!(package.form_settings().is_none());

    let mut mock = MockHost::default();
    mock.enable(package).unwrap();
    assert_eq!(mock.setting(&id, "gap").unwrap(), SettingValue::Integer(2));
    assert!(mock.form_preview(&id).is_err());
}

#[test]
fn refuses_ambiguous_formats_and_unsupported_resource_defaults() {
    let directory = Source::new();
    let grouped: Value = serde_json::from_slice(GROUPED).unwrap();
    let mut v2 = grouped.clone();
    v2["schemaVersion"] = json!(2);
    let mut mixed = v2.clone();
    mixed["fields"] = json!([]);
    let mut wrong_version = v2;
    wrong_version["schemaVersion"] = json!(3);
    let external_image = json!({
        "schemaVersion": 2,
        "groups": [{
            "label": "Image",
            "fields": [{"type": "image", "key": "image", "label": "Image", "default": "example.png"}]
        }]
    });
    for invalid in [grouped, mixed, wrong_version, external_image] {
        project(directory.path(), &serde_json::to_vec(&invalid).unwrap());
        assert!(pack_directory(directory.path()).is_err());
    }

    project(
        directory.path(),
        br#"{"schemaVersion":1,"schemaVersion":2,"groups":[{"label":"Group","fields":[{"type":"boolean","key":"enabled","label":"Enabled","default":true}]}]}"#,
    );
    assert!(pack_directory(directory.path()).is_err());
}
