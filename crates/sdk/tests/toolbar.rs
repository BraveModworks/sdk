use bms_sdk::{
    load_directory, pack_directory, replay_fixture, validate_toolbar, verify_package, MockHost,
    STOCK_LAYOUT,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const MANIFEST: &[u8] = include_bytes!("../../../examples/toolbar-spacing/manifest.json");
const POLICY: &[u8] = include_bytes!("../../../examples/toolbar-spacing/toolbar.json");
const SCENARIO: &[u8] = include_bytes!("../../../examples/fixtures/toolbar-spacing.json");

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/toolbar-spacing")
}

fn replace_field(bytes: &[u8], key: &str, value: Value) -> Vec<u8> {
    let mut parsed: Value = serde_json::from_slice(bytes).unwrap();
    parsed[key] = value;
    serde_json::to_vec(&parsed).unwrap()
}

fn with_magic(bytes: &[u8], magic: &[u8; 8]) -> Vec<u8> {
    let mut changed = bytes.to_vec();
    changed[..8].copy_from_slice(magic);
    let end = changed.len() - 32;
    let checksum = Sha256::digest(&changed[..end]);
    changed[end..].copy_from_slice(&checksum);
    changed
}

#[test]
fn toolbar_policy_accepts_only_bounded_spacing_and_padding() {
    let package = validate_toolbar(MANIFEST, POLICY).unwrap();
    let policy = package.toolbar().unwrap();
    assert_eq!((policy.button_gap_px, policy.horizontal_padding_px), (2, 6));
    assert_eq!(package.layout(), STOCK_LAYOUT);
    assert!(!package.has_tab_layout());
    assert!(!package.has_rows());
    assert!(!package.has_settings());
    assert!(package.file_chooser().is_none());
    for (gap, padding) in [(0, 4), (8, 16)] {
        let policy = json!({"schemaVersion":1,"buttonGapPx":gap,"horizontalPaddingPx":padding});
        assert!(validate_toolbar(MANIFEST, policy.to_string().as_bytes()).is_ok());
    }
    for (key, value) in [
        ("schemaVersion", json!(2)),
        ("buttonGapPx", json!(9)),
        ("buttonGapPx", json!(-1)),
        ("buttonGapPx", json!(2.5)),
        ("buttonGapPx", json!(true)),
        ("horizontalPaddingPx", json!(3)),
        ("horizontalPaddingPx", json!(17)),
        ("horizontalPaddingPx", json!(null)),
        ("hideSecurityIndicators", json!(true)),
        ("buttonWidthPx", json!(1)),
        ("script", json!("arbitrary")),
        ("allowPrivate", json!(true)),
    ] {
        assert!(
            validate_toolbar(MANIFEST, &replace_field(POLICY, key, value)).is_err(),
            "{key}"
        );
    }
    for bad in [
        br#"{"schemaVersion":1,"buttonGapPx":2}"#.as_slice(),
        br#"{"schemaVersion":1,"buttonGapPx":2,"buttonGapPx":3,"horizontalPaddingPx":6}"#,
        br#"{"schemaVersion":1,"buttonGapPx":2,"horizontalPaddingPx":6}{}"#,
    ] {
        assert!(validate_toolbar(MANIFEST, bad).is_err());
    }
}

#[test]
fn manifest_cannot_combine_host_policy_with_guest_capabilities() {
    for (key, value) in [
        (
            "entry",
            json!({"kind":"declarative","path":"../toolbar.json"}),
        ),
        ("entry", json!({"kind":"wasm","path":"toolbar.json"})),
        ("entry", json!({"kind":"declarative","path":"layout.json"})),
        (
            "capabilities",
            json!(["ui.layout.tabs", "ui.layout.toolbar"]),
        ),
        (
            "capabilities",
            json!(["ui.layout.toolbar", "ui.layout.toolbar"]),
        ),
        (
            "capabilities",
            json!(["ui.layout.toolbar", "settings.local"]),
        ),
        ("capabilities", json!(["ui.theme"])),
        ("slots", json!([{"id":"tab-strip","mode":"exclusive"}])),
        ("slots", json!([{"id":"toolbar","mode":"shared"}])),
        ("settingsSchema", json!("settings.schema.json")),
    ] {
        assert!(
            validate_toolbar(&replace_field(MANIFEST, key, value), POLICY).is_err(),
            "{key}"
        );
    }
}

#[test]
fn bundle_kinds_cannot_be_relabelled_even_with_valid_checksum() {
    let examples = [
        (example().join("../compact-layout"), b"BMSDEV01"),
        (example().join("../file-chooser"), b"BMSDEV02"),
        (example(), b"BMSDEV03"),
    ];
    for (path, magic) in &examples {
        let bytes = pack_directory(path).unwrap();
        assert_eq!(&bytes[..8], *magic);
        assert_eq!(bytes, pack_directory(path).unwrap());
        assert_eq!(
            verify_package(&bytes).unwrap(),
            load_directory(path).unwrap()
        );
        for (_, other_magic) in &examples {
            if magic != other_magic {
                assert!(verify_package(&with_magic(&bytes, other_magic)).is_err());
            }
        }
        assert!(verify_package(&with_magic(&bytes, b"BMSDEV99")).is_err());
    }
    let bytes = pack_directory(&example()).unwrap();
    for n in 0..bytes.len() {
        assert!(verify_package(&bytes[..n]).is_err(), "prefix {n}");
    }
}

#[test]
fn mock_rapid_toggle_conflicts_and_restore() {
    let toolbar = load_directory(&example()).unwrap();
    let tabs = load_directory(&example().join("../compact-layout")).unwrap();
    let chooser = load_directory(&example().join("../file-chooser")).unwrap();
    let mut mock = MockHost::default();
    assert!(mock.is_stock());
    for _ in 0..500 {
        mock.enable(toolbar.clone()).unwrap();
        assert_eq!(mock.toolbar(), toolbar.toolbar());
        assert_eq!(mock.layout(), STOCK_LAYOUT);
        assert!(mock.file_chooser().is_none());
        assert!(mock.enable(tabs.clone()).is_err());
        assert!(mock.enable(chooser.clone()).is_err());
        assert!(mock.disable(tabs.id()).is_err());
        assert_eq!(mock.toolbar(), toolbar.toolbar());
        mock.disable(toolbar.id()).unwrap();
        assert!(mock.is_stock());
        assert!(mock.toolbar().is_none());
        mock.enable(tabs.clone()).unwrap();
        assert_eq!(mock.layout(), tabs.layout());
        assert!(mock.toolbar().is_none());
        mock.disable(tabs.id()).unwrap();
        assert!(mock.is_stock());
    }
}

#[test]
fn fixture_requires_matching_policy_and_stock_end() {
    let package = load_directory(&example()).unwrap();
    assert_eq!(replay_fixture(&package, SCENARIO).unwrap(), 6);
    let fixture: Value = serde_json::from_slice(SCENARIO).unwrap();
    for (index, replacement) in [
        (2, json!({"op":"assertToolbarStock"})),
        (2, json!({"op":"assertToolbar"})),
        (
            2,
            json!({"op":"assertToolbar","policy":{"schemaVersion":1,"buttonGapPx":8,"horizontalPaddingPx":6}}),
        ),
        (
            2,
            json!({"op":"assertToolbar","policy":{"schemaVersion":1,"buttonGapPx":9,"horizontalPaddingPx":6}}),
        ),
        (
            4,
            json!({"op":"assertToolbar","policy":serde_json::from_slice::<Value>(POLICY).unwrap()}),
        ),
    ] {
        let mut bad = fixture.clone();
        bad["steps"][index] = replacement;
        assert!(replay_fixture(&package, bad.to_string().as_bytes()).is_err());
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("toolbar-sdk-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // Unique directory created by this test. No external paths are used.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bms"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn cli_workflow_rejects_multiple_payloads_and_settings() {
    let scratch = Scratch::new();
    let source = scratch.0.join("mod");
    fs::create_dir(&source).unwrap();
    for name in ["manifest.json", "toolbar.json"] {
        fs::copy(example().join(name), source.join(name)).unwrap();
    }
    let p = Path::new;
    let output = scratch.0.join("toolbar.bmsdev");
    let fixture = example().join("../fixtures/toolbar-spacing.json");
    assert!(cli(&[p("lint"), &source]).status.success());
    let tested = cli(&[p("test"), p("--host"), p("mock"), &source]);
    assert!(tested.status.success());
    assert!(String::from_utf8(tested.stdout)
        .unwrap()
        .contains("toolbar gap=2 padding=6"));
    assert!(cli(&[
        p("test"),
        p("--host"),
        p("mock"),
        &source,
        p("--scenario"),
        &fixture
    ])
    .status
    .success());
    assert!(cli(&[p("pack"), &source, &output]).status.success());
    assert!(cli(&[p("verify"), &output]).status.success());
    let inspected = cli(&[p("inspect"), &output]);
    assert!(inspected.status.success());
    let metadata: Value = serde_json::from_slice(&inspected.stdout).unwrap();
    assert_eq!(metadata["id"], "org.example.toolbar-spacing");
    assert_eq!(metadata["activation_authorized"], false);
    assert_eq!(metadata["signature_verified"], false);
    for file in [
        "layout.json",
        "file-chooser.json",
        "settings.schema.json",
        "guest.wasm",
    ] {
        let path = source.join(file);
        fs::write(&path, b"{}").unwrap();
        assert!(!cli(&[p("lint"), &source]).status.success(), "{file}");
        fs::remove_file(path).unwrap();
    }
}
