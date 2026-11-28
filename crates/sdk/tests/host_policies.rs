use bms_sdk::{
    load_directory, pack_directory, validate_commands, validate_sidebar, validate_theme,
    verify_package,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

type Validator = fn(&[u8], &[u8]) -> Result<bms_sdk::ValidatedMod, bms_sdk::SdkError>;

#[test]
fn host_manifest_requires_exact_entry_slot_and_capability() {
    for (manifest, policy, validate) in [
        (
            include_bytes!("../../../examples/chrome-theme/manifest.json").as_slice(),
            include_bytes!("../../../examples/chrome-theme/theme.json").as_slice(),
            validate_theme as Validator,
        ),
        (
            include_bytes!("../../../examples/chrome-commands/manifest.json").as_slice(),
            include_bytes!("../../../examples/chrome-commands/commands.json").as_slice(),
            validate_commands as Validator,
        ),
        (
            include_bytes!("../../../examples/reading-sidebar/manifest.json").as_slice(),
            include_bytes!("../../../examples/reading-sidebar/sidebar.json").as_slice(),
            validate_sidebar as Validator,
        ),
    ] {
        let original: Value = serde_json::from_slice(manifest).unwrap();
        assert!(validate(manifest, policy).is_ok());
        for (key, value) in [
            ("capabilities", json!(["ui.layout.tabs"])),
            (
                "capabilities",
                json!([original["capabilities"][0], "settings.local"]),
            ),
            (
                "capabilities",
                json!([original["capabilities"][0], original["capabilities"][0]]),
            ),
            ("entry", json!({"kind":"wasm","path":"guest.wasm"})),
            (
                "entry",
                json!({"kind":"declarative","path":"../theme.json"}),
            ),
            ("slots", json!([{"id":"tab-strip","mode":"exclusive"}])),
            ("settingsSchema", json!("settings.schema.json")),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            assert!(
                validate(bad.to_string().as_bytes(), policy).is_err(),
                "{key}"
            );
        }
    }
}

#[test]
fn all_bundle_kinds_round_trip_and_cross_format_spoofing_fails() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let fixtures = [
        ("compact-layout", b"BMSDEV01"),
        ("file-chooser", b"BMSDEV02"),
        ("toolbar-spacing", b"BMSDEV03"),
        ("chrome-theme", b"BMSDEV04"),
        ("chrome-commands", b"BMSDEV05"),
        ("reading-sidebar", b"BMSDEV06"),
    ];
    for (folder, magic) in fixtures {
        let path = root.join(folder);
        let bytes = pack_directory(&path).unwrap();
        assert_eq!(&bytes[..8], magic);
        assert_eq!(bytes, pack_directory(&path).unwrap());
        assert_eq!(
            verify_package(&bytes).unwrap(),
            load_directory(&path).unwrap()
        );
        for (_, other) in fixtures {
            if other == magic {
                continue;
            }
            let mut altered = bytes.clone();
            altered[..8].copy_from_slice(other);
            let end = altered.len() - 32;
            let checksum = Sha256::digest(&altered[..end]);
            altered[end..].copy_from_slice(&checksum);
            assert!(verify_package(&altered).is_err(), "{folder}");
        }
    }
}

#[test]
fn cli_supports_author_examples_and_does_not_authorize_activation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("host-policies-{}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    for folder in ["chrome-theme", "chrome-commands", "reading-sidebar"] {
        let source = root.join(folder);
        let scenario = root.join("fixtures").join(format!("{folder}.json"));
        let output = scratch.join(format!("{folder}.bmsdev"));
        let run = |args: &[&Path]| {
            Command::new(env!("CARGO_BIN_EXE_bms"))
                .args(args)
                .output()
                .unwrap()
        };
        let p = |s: &'static str| Path::new(s);
        for args in [
            vec![p("lint"), &source],
            vec![p("test"), p("--host"), p("mock"), &source],
            vec![
                p("test"),
                p("--host"),
                p("mock"),
                &source,
                p("--scenario"),
                &scenario,
            ],
            vec![p("pack"), &source, &output],
            vec![p("verify"), &output],
        ] {
            let result = run(&args);
            assert!(
                result.status.success(),
                "{:?}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        let result = run(&[p("inspect"), &output]);
        assert!(result.status.success());
        let inspected: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(inspected["activation_authorized"], false);
        assert_eq!(inspected["signature_verified"], false);
        assert_eq!(inspected["id"], format!("org.example.{folder}"));
        assert!(!run(&[p("chooser-policy"), &output]).status.success());
        fs::remove_file(output).unwrap();
    }
    fs::remove_dir(scratch).unwrap();
}
