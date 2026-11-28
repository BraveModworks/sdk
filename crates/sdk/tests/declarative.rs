use bms_sdk::{load_directory, validate, Layout, MockHost, Setting, STOCK_LAYOUT};
use serde_json::{json, Value};
use std::path::Path;

fn manifest() -> Value {
    json!({
        "schemaVersion": 1,
        "id": "org.example.compact-layout",
        "name": "Compact Layout",
        "version": "0.1.0",
        "sdk": ">=0.1.0 <0.2.0",
        "entry": {"kind": "declarative", "path": "layout.json"},
        "capabilities": ["ui.layout.tabs"],
        "slots": [{"id": "tab-strip", "mode": "exclusive"}],
        "license": "LicenseRef-Example-Only"
    })
}

const LAYOUT: &[u8] = br#"{"tabHeightPx":32,"tabGapPx":2}"#;

fn check(m: &Value) -> bool {
    validate(m.to_string().as_bytes(), LAYOUT, None).is_ok()
}

#[test]
fn valid_manifest_and_layout() {
    let m = validate(manifest().to_string().as_bytes(), LAYOUT, None).unwrap();
    assert_eq!(m.id(), "org.example.compact-layout");
    assert_eq!(
        m.layout(),
        Layout {
            tab_height_px: 32,
            tab_gap_px: 2
        }
    );
}

#[test]
fn manifest_rejects_unknown_and_duplicate_fields() {
    let mut m = manifest();
    m["extra"] = json!(true);
    assert!(!check(&m));
    let duplicate = manifest()
        .to_string()
        .replacen('{', "{\"schemaVersion\":1,", 1);
    assert!(validate(duplicate.as_bytes(), LAYOUT, None).is_err());
}

#[test]
fn ids_and_names_are_bounded() {
    for id in [
        "example",
        "org.example.BAD",
        "org.example.-layout",
        "org..layout",
        "org.example.a--b",
        "org.example.x/evil",
    ] {
        let mut m = manifest();
        m["id"] = json!(id);
        assert!(!check(&m), "{id}");
    }
    let mut m = manifest();
    m["name"] = json!("hello\nworld");
    assert!(!check(&m));
}

#[test]
fn rejects_noncanonical_or_unsupported_version() {
    for range in [
        "*",
        ">=0.1.0",
        ">=0.2.0 <0.3.0",
        ">=0.1.0 <0.1.0",
        ">=0.0.1 <0.1.0",
        ">=0.01.0 <0.2.0",
        ">=0.1.0-alpha <0.2.0",
    ] {
        let mut m = manifest();
        m["sdk"] = json!(range);
        assert!(!check(&m), "{range}");
    }
    let mut m = manifest();
    m["version"] = json!("v0.1");
    assert!(!check(&m));
}

#[test]
fn rejects_guest_traversal_and_external_paths() {
    for path in [
        "../layout.json",
        "/layout.json",
        "C:\\layout.json",
        "layout.json:alternate",
        "guest.wasm",
        "assets/layout.json",
    ] {
        let mut m = manifest();
        m["entry"]["path"] = json!(path);
        assert!(!check(&m), "{path}");
    }
    let mut m = manifest();
    m["entry"]["kind"] = json!("wasm");
    assert!(!check(&m));
}

#[test]
fn rejects_undeclared_or_duplicate_capabilities_and_slots() {
    for caps in [
        json!([]),
        json!(["ui.layout.tabs", "ui.layout.tabs"]),
        json!(["ui.layout.tabs", "network"]),
        json!(["ui.layout.tabs", "settings.local"]),
    ] {
        let mut m = manifest();
        m["capabilities"] = caps;
        assert!(!check(&m));
    }
    let mut m = manifest();
    m["slots"][0]["mode"] = json!("shared");
    assert!(!check(&m));
}

#[test]
fn rejects_invalid_layout_and_large_json() {
    for bytes in [
        br#"{"tabHeightPx":27,"tabGapPx":2}"#.as_slice(),
        br#"{"tabHeightPx":49,"tabGapPx":2}"#,
        br#"{"tabHeightPx":32,"tabGapPx":9}"#,
        br#"{"tabHeightPx":32,"tabGapPx":2,"hideSecurityUI":true}"#,
        br#"{"tabHeightPx":32,"tabHeightPx":32,"tabGapPx":2}"#,
        br#"{"tabHeightPx":32.5,"tabGapPx":2}"#,
    ] {
        assert!(validate(manifest().to_string().as_bytes(), bytes, None).is_err());
    }
    assert!(validate(&vec![b' '; 65_537], LAYOUT, None).is_err());
}

#[test]
fn settings_are_strict_and_consistent() {
    let mut m = manifest();
    m["capabilities"] = json!(["ui.layout.tabs", "settings.local"]);
    m["settingsSchema"] = json!("settings.schema.json");
    let text = m.to_string();
    let good = br#"{"schemaVersion":1,"fields":[{"id":"compact","type":"boolean","default":true},{"id":"gap","type":"integer","min":0,"max":8,"default":2}]}"#;
    assert!(validate(text.as_bytes(), LAYOUT, Some(good)).is_ok());
    assert!(validate(text.as_bytes(), LAYOUT, None).is_err());
    assert!(validate(manifest().to_string().as_bytes(), LAYOUT, Some(good)).is_err());
    for bytes in [
        br#"{"schemaVersion":1,"fields":[{"id":"gap","type":"integer","min":0,"max":8,"default":9}]}"#.as_slice(),
        br#"{"schemaVersion":1,"fields":[{"id":"gap","type":"boolean","default":true},{"id":"gap","type":"boolean","default":false}]}"#,
        br#"{"schemaVersion":1,"fields":[{"id":"gap","type":"boolean","default":true,"execute":"no"}]}"#,
        br#"{"schemaVersion":1,"fields":[{"id":"gap","type":"string","default":"bad"}]}"#,
    ] {
        assert!(validate(text.as_bytes(), LAYOUT, Some(bytes)).is_err());
    }
}

#[test]
fn mock_conflict_and_restore_are_deterministic() {
    let mut host = MockHost::default();
    let first = validate(manifest().to_string().as_bytes(), LAYOUT, None).unwrap();
    let mut other = manifest();
    other["id"] = json!("org.example.other");
    let second = validate(other.to_string().as_bytes(), LAYOUT, None).unwrap();
    assert_eq!(host.layout(), STOCK_LAYOUT);
    host.enable(first.clone()).unwrap();
    assert_eq!(host.layout(), first.layout());
    assert!(host.enable(first.clone()).is_err());
    assert!(host.enable(second.clone()).is_err());
    assert!(host.disable(second.id()).is_err());
    assert_eq!(host.layout(), first.layout());
    host.disable(first.id()).unwrap();
    assert_eq!(host.layout(), STOCK_LAYOUT);
    host.enable(second.clone()).unwrap();
    host.disable(second.id()).unwrap();
    assert_eq!(host.layout(), STOCK_LAYOUT);
}

#[test]
fn example_loads_from_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout");
    assert_eq!(load_directory(&root).unwrap().layout().tab_height_px, 32);
}

#[test]
fn host_ui_metadata_is_read_only_and_matches_the_manifest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout");
    let m = load_directory(&root).unwrap();
    assert_eq!(m.name(), "Compact Layout");
    assert_eq!(m.capabilities(), ["ui.layout.tabs", "settings.local"]);
    let fields: Vec<_> = m.settings().cloned().collect();
    assert_eq!(
        fields,
        [
            Setting::Boolean {
                id: "compact".into(),
                default: true
            },
            Setting::Integer {
                id: "gap".into(),
                min: 0,
                max: 8,
                default: 2
            }
        ]
    );
    assert_eq!(
        serde_json::to_value(&fields[1]).unwrap(),
        json!({"type": "integer", "id": "gap", "min": 0, "max": 8, "default": 2})
    );
    let plain = validate(manifest().to_string().as_bytes(), LAYOUT, None).unwrap();
    assert_eq!(plain.settings().count(), 0);
}
