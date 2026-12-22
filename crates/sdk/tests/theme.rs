use bms_sdk::{
    compose_theme, load_directory, replay_fixture, validate_theme, MockHost, ThemeClaim,
    ThemePolicy, STOCK_LAYOUT,
};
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

fn shared_manifest(id: &str) -> Vec<u8> {
    changed(MANIFEST, "slots", json!([{"id":id, "mode":"shared-v1"}]))
}

#[test]
fn shared_theme_requires_an_explicit_versioned_slot() {
    use ThemeClaim::{Accent, Surface, Whole};

    let whole = validate_theme(MANIFEST, POLICY).unwrap();
    assert_eq!(whole.theme_claim(), Some(Whole));
    for (id, claim) in [
        ("chrome-theme.surface", Surface),
        ("chrome-theme.accent", Accent),
    ] {
        let manifest = shared_manifest(id);
        let package = validate_theme(&manifest, POLICY).unwrap();
        assert_eq!(package.theme_claim(), Some(claim));
        assert_eq!(package.theme(), whole.theme());
        assert!(validate_theme(
            &manifest,
            &changed(POLICY, "accentForeground", json!("#FFD166"))
        )
        .is_err());
    }
    for slots in [
        json!([{"id":"chrome-theme", "mode":"shared-v1"}]),
        json!([{"id":"chrome-theme.surface", "mode":"exclusive"}]),
        json!([{"id":"chrome-theme.accent", "mode":"shared-v2"}]),
        json!([{"id":"chrome-theme.other", "mode":"shared-v1"}]),
        json!([{"id":"chrome-theme.accent", "mode":"shared-v1"}, {"id":"chrome-theme.surface", "mode":"shared-v1"}]),
    ] {
        assert!(validate_theme(&changed(MANIFEST, "slots", slots), POLICY).is_err());
    }
    let toolbar = changed(
        include_bytes!("../../../examples/toolbar-spacing/manifest.json"),
        "slots",
        json!([{"id":"chrome-theme.accent", "mode":"shared-v1"}]),
    );
    assert!(bms_sdk::validate_toolbar(
        &toolbar,
        include_bytes!("../../../examples/toolbar-spacing/toolbar.json")
    )
    .is_err());
}

#[test]
fn complementary_claims_compose_in_either_order_and_validate_the_result() {
    use ThemeClaim::{Accent, Surface, Whole};

    let dark = validate_theme(MANIFEST, POLICY).unwrap().theme().unwrap();
    let blue: ThemePolicy = serde_json::from_value(json!({
        "schemaVersion":1, "surface":"#000000", "foreground":"#DDDDDD",
        "accent":"#00DDFF", "accentForeground":"#000000"
    }))
    .unwrap();
    let combined = ThemePolicy {
        accent: blue.accent,
        accent_foreground: blue.accent_foreground,
        ..dark
    };
    for parts in [
        [(Surface, dark), (Accent, blue)],
        [(Accent, blue), (Surface, dark)],
    ] {
        assert_eq!(compose_theme(&parts).unwrap(), combined);
    }
    assert!(compose_theme(&[]).is_err());
    for claim in [Whole, Surface, Accent] {
        assert_eq!(compose_theme(&[(claim, dark)]).unwrap(), dark);
        assert!(compose_theme(&[(claim, dark), (claim, blue)]).is_err());
        assert!(compose_theme(&[(claim, dark), (Whole, blue)]).is_err());
        assert!(compose_theme(&[(Whole, dark), (claim, blue)]).is_err());
    }
    // Both fallbacks pass alone, but the accent disappears on the other surface.
    let light = ThemePolicy {
        surface: dark.foreground,
        foreground: dark.surface,
        accent: dark.surface,
        accent_foreground: dark.foreground,
        ..dark
    };
    assert_eq!(compose_theme(&[(Accent, light)]).unwrap(), light);
    assert!(compose_theme(&[(Surface, dark), (Accent, light)]).is_err());

    // A valid combination cannot rescue an invalid standalone fallback.
    let invalid = ThemePolicy {
        surface: blue.accent,
        ..blue
    };
    assert!(compose_theme(&[(Surface, dark), (Accent, invalid)]).is_err());
}
