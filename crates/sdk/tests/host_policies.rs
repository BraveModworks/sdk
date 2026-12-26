use bms_sdk::{
    load_directory, pack_directory, project::ProjectKind, validate_commands, validate_sidebar,
    validate_theme, verify_package, MockHost,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

type Validator = fn(&[u8], &[u8]) -> Result<bms_sdk::ValidatedMod, bms_sdk::SdkError>;

const INTERACTION_EXAMPLES: [(&str, ProjectKind); 4] = [
    ("mouse-gestures", ProjectKind::Gestures),
    ("tab-mouse-actions", ProjectKind::TabActions),
    ("bar-auto-hide", ProjectKind::AutoHide),
    ("split-tiles", ProjectKind::SplitView),
];

fn example_files(folder: &str, kind: ProjectKind) -> (Value, Value) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(folder);
    let read = |name: String| serde_json::from_slice(&fs::read(root.join(name)).unwrap()).unwrap();
    (
        read("manifest.json".into()),
        read(format!("{}.json", kind.as_str())),
    )
}

#[test]
fn interaction_manifests_require_their_own_entry_slot_and_capability() {
    for (folder, kind) in INTERACTION_EXAMPLES {
        let (manifest, policy) = example_files(folder, kind);
        let policy = policy.to_string();
        let validate = |manifest: &Value| {
            kind.validate(manifest.to_string().as_bytes(), policy.as_bytes(), None)
        };
        let package = validate(&manifest).unwrap();
        assert!(!package.has_tab_layout() && !package.has_rows() && !package.has_settings());
        assert!(package.sidebar().is_none() && package.commands().is_none());
        for (_, other) in INTERACTION_EXAMPLES {
            let bytes = manifest.to_string();
            let matches = other.validate(bytes.as_bytes(), policy.as_bytes(), None);
            assert_eq!(matches.is_ok(), other == kind, "{folder}: {other:?}");
        }
        let capability = &manifest["capabilities"][0];
        for (key, value) in [
            ("capabilities", json!(["ui.layout.tabs"])),
            ("capabilities", json!([capability, "settings.local"])),
            ("capabilities", json!([capability, capability])),
            ("capabilities", json!([capability, "ui.command"])),
            ("entry", json!({"kind":"wasm","path":"guest.wasm"})),
            ("slots", json!([{"id":"tab-strip","mode":"exclusive"}])),
            (
                "slots",
                json!([{"id":manifest["slots"][0]["id"],"mode":"shared-v1"}]),
            ),
            ("settingsSchema", json!("settings.schema.json")),
        ] {
            let mut bad = manifest.clone();
            bad[key] = value;
            assert!(validate(&bad).is_err(), "{folder}: {key}");
        }
    }
}

#[test]
fn interaction_presets_follow_the_setting_and_reject_a_bad_alternative() {
    for (folder, kind) in INTERACTION_EXAMPLES {
        let (mut manifest, first) = example_files(folder, kind);
        manifest["settingsSchema"] = json!("settings.schema.json");
        manifest["capabilities"]
            .as_array_mut()
            .unwrap()
            .push(json!("settings.local"));
        let mut second = first.clone();
        match kind {
            ProjectKind::Gestures => second["minStrokePx"] = json!(60),
            ProjectKind::TabActions => second["wheel"]["wrap"] = json!(true),
            ProjectKind::AutoHide => second["regions"] = json!(["bookmarkBar"]),
            _ => second["layout"] = json!("columns"),
        }
        let settings = json!({"schemaVersion":2,"groups":[{"label":"Behavior","fields":[
            {"key":"mode","type":"choice","label":"Mode","options":["One","Two"],"default":"Two"}
        ]}]})
        .to_string();
        let mut payload = json!({"schemaVersion":2,"setting":"mode","presets":[
            {"value":"One","policy":first},{"value":"Two","policy":second}
        ]});
        let validate = |payload: &Value| {
            kind.validate(
                manifest.to_string().as_bytes(),
                payload.to_string().as_bytes(),
                Some(settings.as_bytes()),
            )
        };
        let package = validate(&payload).unwrap();
        // Fixed getters fail closed for settings-bound packages.
        assert!(package.gestures().is_none() && package.tab_actions().is_none());
        assert!(package.auto_hide().is_none() && package.split_view().is_none());
        let id = package.id().to_owned();
        let default = package.default_policy();
        let mut mock = MockHost::default();
        mock.enable(package).unwrap();
        assert_eq!(mock.preview_policy(false, false), default);
        assert!(mock.preview_policy(true, false).is_none());
        mock.edit_form_setting(&id, "mode", Some(&json!("One")))
            .unwrap();
        assert_ne!(mock.preview_policy(false, false), default);
        mock.disable(&id).unwrap();
        assert!(mock.is_stock());

        payload["presets"][0]["policy"]["unexpected"] = json!(true);
        assert!(validate(&payload).is_err(), "{folder}");
    }
}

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
        ("mouse-gestures", b"BMSDEV07"),
        ("tab-mouse-actions", b"BMSDEV08"),
        ("bar-auto-hide", b"BMSDEV09"),
        ("split-tiles", b"BMSDEV10"),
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
    for folder in [
        "chrome-theme",
        "chrome-commands",
        "reading-sidebar",
        "mouse-gestures",
        "tab-mouse-actions",
        "bar-auto-hide",
        "split-tiles",
    ] {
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
