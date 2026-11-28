use bms_sdk::{load_directory, pack_directory, replay_fixture, verify_package, MockHost};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::Command};

const EXAMPLES: [(&str, &str, &str); 4] = [
    ("toolbar-presets", "toolbar.json", "toolbar-policy"),
    ("sidebar-presets", "sidebar.json", "sidebar-policy"),
    ("chooser-presets", "file-chooser.json", "chooser-policy"),
    ("command-presets", "commands.json", "commands-policy"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn all_author_presets_replay_and_inspect_without_native_authority() {
    for (folder, payload, command) in EXAMPLES {
        let source = root().join(folder);
        let bytes = pack_directory(&source).unwrap();
        let package = verify_package(&bytes).unwrap();
        assert_eq!(package, load_directory(&source).unwrap());
        assert!(package.file_chooser().is_none());
        assert!(package.toolbar().is_none());
        assert!(package.commands().is_none());
        assert!(package.sidebar().is_none());
        assert!(!package.has_tab_layout());
        let scenario = fs::read(root().join("fixtures").join(format!("{folder}.json"))).unwrap();
        assert!(replay_fixture(&package, &scenario).unwrap() >= 8);
        let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{folder}-{}.bmsdev", std::process::id()));
        fs::write(&bundle, &bytes).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_bms"))
            .arg(command)
            .arg(&bundle)
            .output()
            .unwrap();
        fs::remove_file(&bundle).unwrap();
        assert!(output.status.success());
        let inspected: Value = serde_json::from_slice(&output.stdout).unwrap();
        let expected: Value =
            serde_json::from_slice(&fs::read(source.join(payload)).unwrap()).unwrap();
        assert_eq!(inspected["policy"], expected);
        assert_eq!(inspected["signature_verified"], false);
        assert_eq!(inspected["activation_authorized"], false);
    }
}

#[test]
fn invalid_alternatives_are_rejected_even_if_never_selected() {
    for (folder, payload, _) in EXAMPLES {
        let source = root().join(folder);
        let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("invalid-{folder}-{}", std::process::id()));
        fs::create_dir(&scratch).unwrap();
        for file in ["manifest.json", "settings.schema.json"] {
            fs::copy(source.join(file), scratch.join(file)).unwrap();
        }
        let valid: Value =
            serde_json::from_slice(&fs::read(source.join(payload)).unwrap()).unwrap();
        for case in 0..6 {
            let mut invalid = valid.clone();
            match case {
                0 => invalid["setting"] = json!("missing"),
                1 => invalid["presets"][1]["value"] = valid["presets"][0]["value"].clone(),
                2 => invalid["presets"][1]["value"] = json!("undeclared"),
                3 => invalid["presets"][1]["policy"]["schemaVersion"] = json!(2),
                4 => invalid["presets"][1]["policy"]["unexpected"] = json!(true),
                _ => {
                    invalid["presets"].as_array_mut().unwrap().pop();
                }
            }
            fs::write(scratch.join(payload), invalid.to_string()).unwrap();
            assert!(pack_directory(&scratch).is_err(), "{folder}: {case}");
        }
        for file in ["manifest.json", "settings.schema.json", payload] {
            fs::remove_file(scratch.join(file)).unwrap();
        }
        fs::remove_dir(scratch).unwrap();
    }
}

#[test]
fn sidebar_retires_only_on_successful_changed_configuration() {
    use bms_sdk::sidebar::SidebarOpen;
    let package = load_directory(&root().join("sidebar-presets")).unwrap();
    let request = SidebarOpen {
        window: 1,
        target_generation: 1,
        private: false,
        granted: true,
        user_gesture: true,
        slot_available: true,
    };
    let mut host = MockHost::default();
    host.enable(package.clone()).unwrap();
    host.open_sidebar(request).unwrap();
    let initial = host.visible_sidebar(false).unwrap().clone();
    assert!(host
        .edit_form_setting(package.id(), "mode", Some(&json!("unknown")))
        .is_err());
    assert_eq!(host.visible_sidebar(false), Some(&initial));
    host.edit_form_setting(package.id(), "mode", Some(&json!("Reading")))
        .unwrap();
    assert_eq!(host.visible_sidebar(false), Some(&initial));
    host.edit_form_setting(package.id(), "mode", Some(&json!("Navigation")))
        .unwrap();
    assert!(host.visible_sidebar(false).is_none());
    assert!(host
        .open_sidebar(SidebarOpen {
            private: true,
            ..request
        })
        .is_err());
    host.open_sidebar(request).unwrap();
    assert_eq!(host.visible_sidebar(false).unwrap().width_px, 420);
    host.disable(package.id()).unwrap();
    assert!(host.is_stock());
}
