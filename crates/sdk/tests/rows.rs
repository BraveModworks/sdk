use bms_sdk::{
    rows::{RowMember, RowModel, ACTIVE, COLLAPSED_HEADER, GROUP_HEADER, PRIMARY_ONLY},
    validate,
};
use serde_json::json;
fn manifest(caps: serde_json::Value) -> serde_json::Value {
    json!({"schemaVersion":1,"id":"org.example.rows","name":"Rows","version":"0.1.0",
        "sdk":">=0.1.0 <0.2.0","entry":{"kind":"declarative","path":"layout.json"},
        "capabilities":caps,"slots":[{"id":"tab-strip","mode":"exclusive"}],"license":"LicenseRef-Example-Only"})
}
const LAYOUT: &[u8] = br#"{"tabHeightPx":32,"tabGapPx":2}"#;
#[test]
fn rows_declaration_is_explicit_and_optional() {
    for (caps, declared) in [
        (json!(["ui.layout.tabs"]), false),
        (json!(["ui.layout.tabs", "ui.layout.rows"]), true),
    ] {
        let m = manifest(caps);
        assert_eq!(
            validate(m.to_string().as_bytes(), LAYOUT, None)
                .unwrap()
                .has_rows(),
            declared
        );
    }
    for caps in [
        json!(["ui.layout.rows"]),
        json!(["ui.layout.tabs", "ui.layout.rows", "ui.layout.rows"]),
        json!(["ui.layout.tabs", "ui.layout.rows", "network"]),
        json!(["ui.layout.tabs", "ui.layout.rows", "settings.local"]),
    ] {
        assert!(validate(manifest(caps).to_string().as_bytes(), LAYOUT, None).is_err());
    }
    let mut m = manifest(json!([
        "ui.layout.tabs",
        "ui.layout.rows",
        "settings.local"
    ]));
    m["settingsSchema"] = json!("settings.schema.json");
    assert!(validate(
        m.to_string().as_bytes(),
        LAYOUT,
        Some(br#"{"schemaVersion":1,"fields":[{"type":"boolean","id":"enabled","default":true}]}"#)
    )
    .unwrap()
    .has_rows());
}
fn model() -> RowModel {
    RowModel {
        width_px: 640,
        height_px: 32,
        gap_px: 2,
        row_gap_px: 4,
        items: vec![
            RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER, 1),
            RowMember(140, 64, ACTIVE, 1),
            RowMember(140, 64, 0, 1),
        ],
    }
}
#[test]
fn topology_and_positional_assignment_are_validated() {
    let m = model();
    assert!(m.valid());
    assert_eq!(m.assignment_rows(&[0, 1, 1]), Some(2));
    assert_eq!(m.assignment_rows(&[0, 0, 0]), Some(1));
    assert_eq!(m.assignment_rows(&[0, 2, 2]), None);
    assert_eq!(m.assignment_rows(&[1, 0, 0]), None);
    assert_eq!(m.assignment_rows(&[0, 1]), None);
    for item in [
        RowMember(56, 55, PRIMARY_ONLY | GROUP_HEADER, 1),
        RowMember(56, 56, GROUP_HEADER, 1),
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER, 0),
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER | ACTIVE, 1),
        RowMember(56, 56, 128, 1),
    ] {
        let mut m = model();
        m.items[0] = item;
        assert!(!m.valid());
    }
    let mut m = model();
    m.items[2].2 = ACTIVE;
    assert!(!m.valid());
    let mut m = model();
    m.items[2].3 = 2;
    assert!(!m.valid());
    let mut m = model();
    m.items[2] = m.items[0];
    assert!(!m.valid());
}

#[test]
fn collapsed_header_is_explicit_and_has_no_visible_members() {
    let mut m = model();
    m.items.insert(
        0,
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER | COLLAPSED_HEADER, 2),
    );
    assert!(m.valid());
    assert_eq!(m.assignment_rows(&[0, 0, 1, 1]), Some(2));
    assert_eq!(m.assignment_rows(&[1, 0, 1, 1]), None);
    let mut inconsistent = m.clone();
    inconsistent.items.push(RowMember(140, 64, 0, 2));
    assert!(!inconsistent.valid());
    let mut missing = m.clone();
    missing.items[0].2 &= !COLLAPSED_HEADER;
    assert!(!missing.valid());
    let mut wrong = m.clone();
    wrong.items[0].2 &= !GROUP_HEADER;
    assert!(!wrong.valid());
    m.items[0].2 |= ACTIVE;
    assert!(!m.valid());
}
