use bms_sdk::{load_directory, replay_fixture, validate_theme, MockHost, STOCK_LAYOUT};
use serde_json::{json, Value};
use std::path::Path;

const MANIFEST: &[u8] = include_bytes!("../../../examples/chrome-theme/manifest.json");
const POLICY: &[u8] = include_bytes!("../../../examples/chrome-theme/theme.json");
const SCENARIO: &[u8] = include_bytes!("../../../examples/fixtures/chrome-theme.json");

fn changed(bytes: &[u8], key: &str, value: Value) -> Vec<u8> {
    let mut parsed: Value = serde_json::from_slice(bytes).unwrap();
    parsed[key] = value;
    serde_json::to_vec(&parsed).unwrap()
}

#[test]
fn opaque_rgb_and_contrast_are_checked() {
    let package = validate_theme(MANIFEST, POLICY).unwrap();
    let policy = package.theme().unwrap();
    assert_eq!(policy.surface.channels(), [32, 36, 42]);
    assert!(policy.foreground.contrast(policy.surface) >= 4.5);
    assert!(policy.accent_foreground.contrast(policy.accent) >= 4.5);
    assert!(policy.accent.contrast(policy.surface) >= 3.0);
    assert_eq!(package.layout(), STOCK_LAYOUT);
    assert!(!package.has_tab_layout());
    for (key, value) in [
        ("schemaVersion", json!(2)),
        ("surface", json!("#20242")),
        ("surface", json!("#20242A00")),
        ("surface", json!("#GGGGGG")),
        ("surface", json!("rgb(0,0,0)")),
        ("surface", json!("#\u{ff11}\u{ff12}\u{ff13}")),
        ("foreground", json!("#20242A")),
        ("accentForeground", json!("#FFD166")),
        ("accent", json!("#20242A")),
        ("accent", json!("#FFFFFF ")),
        ("addressBar", json!("#FFFFFF")),
        ("allowPrivate", json!(true)),
        ("css", json!("body {}")),
    ] {
        assert!(
            validate_theme(MANIFEST, &changed(POLICY, key, value)).is_err(),
            "{key}"
        );
    }
    let low = json!({"schemaVersion":1,"surface":"#FFFFFF","foreground":"#777777","accent":"#000000","accentForeground":"#FFFFFF"});
    assert!(validate_theme(MANIFEST, low.to_string().as_bytes()).is_err());
    let high = changed(low.to_string().as_bytes(), "foreground", json!("#767676"));
    assert!(validate_theme(MANIFEST, &high).is_ok());
    let duplicate = br##"{"schemaVersion":1,"surface":"#20242A","surface":"#FFFFFF","foreground":"#FFFFFF","accent":"#FFD166","accentForeground":"#20242A"}"##;
    assert!(validate_theme(MANIFEST, duplicate).is_err());
}

#[test]
fn theme_is_independent_and_system_preferences_override_it() {
    let package = validate_theme(MANIFEST, POLICY).unwrap();
    let mut host = MockHost::default();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout");
    let tabs = load_directory(&example).unwrap();
    for _ in 0..500 {
        assert!(host.is_stock());
        host.enable(package.clone()).unwrap();
        assert_eq!(host.theme(false, false), package.theme());
        assert!(host.theme(true, false).is_none());
        assert!(host.theme(false, true).is_none());
        assert!(host.theme(true, true).is_none());
        assert!(host.enable(tabs.clone()).is_err());
        assert_eq!(host.layout(), STOCK_LAYOUT);
        assert!(host.commands().is_none());
        host.disable(package.id()).unwrap();
        assert!(host.theme(false, false).is_none());
    }
    assert!(host.is_stock());
    assert_eq!(replay_fixture(&package, SCENARIO).unwrap(), 7);
    let mut bad: Value = serde_json::from_slice(SCENARIO).unwrap();
    bad["steps"][3]["private"] = json!(false);
    assert!(replay_fixture(&package, bad.to_string().as_bytes()).is_err());
}
