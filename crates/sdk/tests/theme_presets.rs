use bms_sdk::{load_directory, pack_directory, replay_fixture, verify_package, MockHost};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf, process::Command};

const MANIFEST: &[u8] = include_bytes!("../../../examples/theme-presets/manifest.json");
const THEME: &[u8] = include_bytes!("../../../examples/theme-presets/theme.json");
const SETTINGS: &[u8] = include_bytes!("../../../examples/theme-presets/settings.schema.json");
const SCENARIO: &[u8] = include_bytes!("../../../examples/fixtures/theme-presets.json");

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/theme-presets")
}

#[test]
fn arbitrary_palettes_apply_only_in_the_mock_and_reset_to_stock() {
    let package = load_directory(&example()).unwrap();
    let bytes = pack_directory(&example()).unwrap();
    assert_eq!(verify_package(&bytes).unwrap(), package);
    assert_eq!(package.theme_claim(), None);
    let presets = package.theme_presets().unwrap();
    assert_eq!(presets.setting(), "palette");
    assert_eq!(presets.presets().len(), 3);
    let mut host = MockHost::default();
    host.enable(package.clone()).unwrap();
    assert_eq!(host.theme(false, false), presets.palette("Midnight"));
    host.edit_form_setting(package.id(), "palette", Some(&json!("Paper")))
        .unwrap();
    assert_eq!(host.theme(false, false), presets.palette("Paper"));
    for (id, key, value) in [
        ("org.example.other", "palette", json!("Nord")),
        (package.id(), "other", json!("Nord")),
        (package.id(), "palette", json!("unknown")),
        (package.id(), "palette", json!(false)),
        (package.id(), "palette", json!({"surface":"#FFFFFF"})),
    ] {
        assert!(host.edit_form_setting(id, key, Some(&value)).is_err());
        assert_eq!(host.theme(false, false), presets.palette("Paper"));
    }
    assert!(host
        .restore_form_settings(
            package.id(),
            &BTreeMap::from([("palette".into(), json!("unknown")),])
        )
        .is_err());
    assert_eq!(host.theme(false, false), presets.palette("Paper"));
    assert!(host.theme(true, false).is_none());
    assert!(host.theme(false, true).is_none());
    host.disable(package.id()).unwrap();
    assert!(host.is_stock());
    host.enable(package.clone()).unwrap();
    assert_eq!(host.theme(false, false), presets.palette("Midnight"));
    assert_eq!(replay_fixture(&package, SCENARIO).unwrap(), 12);
}

struct Source(PathBuf);
impl Source {
    fn new(case: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("theme-presets-{case}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("manifest.json"), MANIFEST).unwrap();
        Self(root)
    }

    fn write(&self, theme: &Value, settings: &Value) {
        fs::write(self.0.join("theme.json"), theme.to_string()).unwrap();
        fs::write(self.0.join("settings.schema.json"), settings.to_string()).unwrap();
    }

    fn reject(&self, theme: &Value, settings: &Value) {
        self.write(theme, settings);
        assert!(pack_directory(&self.0).is_err());
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        for name in ["manifest.json", "theme.json", "settings.schema.json"] {
            fs::remove_file(self.0.join(name)).unwrap();
        }
        fs::remove_dir(&self.0).unwrap();
    }
}

#[test]
fn malformed_or_incomplete_mapping_is_refused_before_packing() {
    let s = Source::new("invalid");
    let theme: Value = serde_json::from_slice(THEME).unwrap();
    let settings: Value = serde_json::from_slice(SETTINGS).unwrap();
    s.write(&theme, &settings);
    assert!(pack_directory(&s.0).is_ok());

    for (key, value) in [
        ("schemaVersion", json!(3)),
        ("setting", json!("missing")),
        ("presets", json!([])),
        ("presets", json!([theme["presets"][0].clone()])),
        (
            "presets",
            json!([
                theme["presets"][0].clone(),
                theme["presets"][0].clone(),
                theme["presets"][2].clone()
            ]),
        ),
        ("css", json!("* {}")),
    ] {
        let mut bad = theme.clone();
        bad[key] = value;
        s.reject(&bad, &settings);
    }
    for (key, value) in [
        ("value", json!("not declared")),
        (
            "palette",
            json!({"schemaVersion":1,"surface":"#FFFFFF","foreground":"#FFFFFF","accent":"#000000","accentForeground":"#FFFFFF"}),
        ),
        (
            "palette",
            json!({"schemaVersion":1,"surface":"#12131A","foreground":"#FFFFFF","accent":"#999999","accentForeground":"#000000","addressBar":"#000000"}),
        ),
    ] {
        let mut bad = theme.clone();
        bad["presets"][1][key] = value;
        s.reject(&bad, &settings);
    }
    for field in [
        json!({"key":"palette","type":"text","label":"Theme","max":120,"default":"Midnight"}),
        json!({"key":"palette","type":"select","label":"Theme","source":"fonts","default":"Midnight"}),
        json!({"key":"palette","type":"select","label":"Theme","options":["Midnight","Paper","Nord","Missing"],"default":"Midnight"}),
    ] {
        let mut bad = settings.clone();
        bad["groups"][0]["fields"][0] = field;
        s.reject(&theme, &bad);
    }
    let mut hidden = settings.clone();
    hidden["groups"][0]["fields"][0]["showIf"] = json!("enabled");
    hidden["groups"][0]["fields"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "key":"enabled","type":"boolean","label":"Enabled","default":false
        }));
    s.reject(&theme, &hidden);
    // Even a duplicate with the same value is malformed.
    s.write(&theme, &settings);
    let duplicate = String::from_utf8(THEME.to_vec()).unwrap().replace(
        "\"setting\": \"palette\"",
        "\"setting\": \"palette\", \"setting\": \"palette\"",
    );
    fs::write(s.0.join("theme.json"), duplicate).unwrap();
    assert!(pack_directory(&s.0).is_err());

    s.write(&theme, &settings);
    let mut no_settings: Value = serde_json::from_slice(MANIFEST).unwrap();
    no_settings
        .as_object_mut()
        .unwrap()
        .remove("settingsSchema");
    no_settings["capabilities"] = json!(["ui.theme"]);
    fs::write(s.0.join("manifest.json"), no_settings.to_string()).unwrap();
    fs::remove_file(s.0.join("settings.schema.json")).unwrap();
    assert!(pack_directory(&s.0).is_err());
    fs::write(s.0.join("settings.schema.json"), SETTINGS).unwrap();
}

#[test]
fn inspection_distinguishes_v2_from_static_policy_without_authority() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "theme-presets-inspect-{}.bmsdev",
        std::process::id()
    ));
    fs::write(&path, pack_directory(&example()).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bms"))
        .arg("theme-policy")
        .arg(&path)
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(output.status.success());
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        record["policy"],
        serde_json::from_slice::<Value>(THEME).unwrap()
    );
    assert_eq!(record["settings"]["defaults"]["palette"], "Midnight");
    assert_eq!(record["signature_verified"], false);
    assert_eq!(record["activation_authorized"], false);
}

#[test]
fn shared_slots_reject_settings_even_with_a_static_palette() {
    let source = Source::new("shared");
    let mut manifest: Value = serde_json::from_slice(MANIFEST).unwrap();
    manifest["slots"] = json!([{"id":"chrome-theme.surface","mode":"shared-v1"}]);
    fs::write(source.0.join("manifest.json"), manifest.to_string()).unwrap();
    fs::write(source.0.join("settings.schema.json"), SETTINGS).unwrap();
    for payload in [
        THEME,
        include_bytes!("../../../examples/chrome-theme/theme.json"),
    ] {
        fs::write(source.0.join("theme.json"), payload).unwrap();
        assert!(pack_directory(&source.0).is_err());
    }
}
