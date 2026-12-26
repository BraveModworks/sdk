use bms_sdk::pack_directory;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

#[test]
fn native_policy_inspection_is_typed_digest_bound_and_never_authorized() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("native-policy-inspection-{}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    let commands = [
        "theme-policy",
        "commands-policy",
        "sidebar-policy",
        "gestures-policy",
        "tab-actions-policy",
        "auto-hide-policy",
        "split-view-policy",
    ];
    for (folder, policy_file, expected_command) in [
        ("compact-layout", "layout.json", None),
        ("file-chooser", "chooser.json", None),
        ("toolbar-spacing", "toolbar.json", None),
        ("chrome-theme", "theme.json", Some("theme-policy")),
        ("chrome-commands", "commands.json", Some("commands-policy")),
        ("reading-sidebar", "sidebar.json", Some("sidebar-policy")),
        ("mouse-gestures", "gestures.json", Some("gestures-policy")),
        (
            "tab-mouse-actions",
            "tab-actions.json",
            Some("tab-actions-policy"),
        ),
        ("bar-auto-hide", "auto-hide.json", Some("auto-hide-policy")),
        ("split-tiles", "split-view.json", Some("split-view-policy")),
    ] {
        let source = examples.join(folder);
        let bundle = scratch.join(format!("{folder}.bmsdev"));
        let bytes = pack_directory(&source).unwrap();
        fs::write(&bundle, &bytes).unwrap();
        let run = |command: &str| {
            Command::new(env!("CARGO_BIN_EXE_bms"))
                .arg(command)
                .arg(&bundle)
                .output()
                .unwrap()
        };
        for command in commands {
            let output = run(command);
            if Some(command) != expected_command {
                assert!(!output.status.success(), "{folder}: {command}");
                assert!(output.stdout.is_empty());
                continue;
            }
            assert!(
                output.status.success(),
                "{:?}",
                String::from_utf8_lossy(&output.stderr)
            );
            let data: Value = serde_json::from_slice(&output.stdout).unwrap();
            let expected: Value =
                serde_json::from_slice(&fs::read(source.join(policy_file)).unwrap()).unwrap();
            assert_eq!(data["policy"], expected);
            assert_eq!(data["schema_version"], 1);
            assert_eq!(data["id"], format!("org.example.{folder}"));
            assert_eq!(data["version"], "0.1.0");
            assert_eq!(data["sha256"], format!("{:x}", Sha256::digest(&bytes)));
            assert_eq!(data["signature_verified"], false);
            assert_eq!(data["activation_authorized"], false);
            assert_eq!(run(command).stdout, output.stdout);
            let mut corrupted = bytes.clone();
            let last = corrupted.len() - 1;
            corrupted[last] ^= 1;
            fs::write(&bundle, corrupted).unwrap();
            let rejected = run(command);
            assert!(!rejected.status.success());
            assert!(rejected.stdout.is_empty());
            fs::write(&bundle, &bytes).unwrap();
        }
        fs::remove_file(bundle).unwrap();
    }
    fs::remove_dir(scratch).unwrap();
}
