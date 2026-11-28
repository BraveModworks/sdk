use bms_sdk::{load_directory, pack_directory, verify_package, MockHost};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const SETTINGS: &[u8] =
    include_bytes!("../../../docs/mod-settings/examples/file-chooser.settings.schema.json");

struct Source {
    root: PathBuf,
    payload: &'static str,
    manifest: Value,
}

impl Source {
    fn new(example: &str, payload: &'static str) -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "host-settings-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let example = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(example);
        fs::copy(example.join(payload), root.join(payload)).unwrap();
        let manifest =
            serde_json::from_slice(&fs::read(example.join("manifest.json")).unwrap()).unwrap();
        Self {
            root,
            payload,
            manifest,
        }
    }

    fn with_settings(&self) -> Value {
        let mut manifest = self.manifest.clone();
        manifest["capabilities"]
            .as_array_mut()
            .unwrap()
            .push(json!("settings.local"));
        manifest["settingsSchema"] = json!("settings.schema.json");
        manifest
    }

    fn write(&self, manifest: &Value, schema: Option<&[u8]>) {
        fs::write(
            self.root.join("manifest.json"),
            serde_json::to_vec(manifest).unwrap(),
        )
        .unwrap();
        let path = self.root.join("settings.schema.json");
        if let Some(bytes) = schema {
            fs::write(path, bytes).unwrap();
        } else if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        for file in [
            "manifest.json",
            self.payload,
            "settings.schema.json",
            "test.bmsdev",
        ] {
            let _ = fs::remove_file(self.root.join(file));
        }
        let _ = fs::remove_dir(&self.root);
    }
}

#[test]
fn all_host_policies_can_use_author_defined_grouped_settings() {
    for (example, payload) in [
        ("file-chooser", "file-chooser.json"),
        ("toolbar-spacing", "toolbar.json"),
        ("chrome-theme", "theme.json"),
        ("chrome-commands", "commands.json"),
        ("reading-sidebar", "sidebar.json"),
    ] {
        let source = Source::new(example, payload);
        source.write(&source.manifest, None);
        let legacy = pack_directory(&source.root).unwrap();
        assert!(verify_package(&legacy).unwrap().form_settings().is_none());
        let manifest = source.with_settings();
        source.write(&manifest, Some(SETTINGS));
        let bundle = pack_directory(&source.root).unwrap();
        assert_eq!(&legacy[..8], &bundle[..8]);
        let package = verify_package(&bundle).unwrap();
        assert_eq!(package, load_directory(&source.root).unwrap());
        assert!(!package.has_tab_layout());
        assert!(!package.has_settings());
        assert_eq!(
            package.form_settings().unwrap().defaults()["theme"],
            "system"
        );

        let id = package.id().to_owned();
        let mut host = MockHost::default();
        host.enable(package).unwrap();
        assert!(host.form_preview("org.example.other").is_err());
        let mut preview = host.form_preview(&id).unwrap();
        preview.set("theme", &json!("solar")).unwrap();
        assert_eq!(preview.value("theme"), Some(&json!("solar")));
        assert!(preview.set("theme", &json!("undeclared")).is_err());
        assert_eq!(preview.value("theme"), Some(&json!("solar")));
        assert!(preview.set("offerClipboardImages", &json!(true)).is_err());
        preview.reset("theme").unwrap();
        assert_eq!(preview.value("theme"), Some(&json!("system")));
        host.disable(&id).unwrap();
        assert!(host.is_stock());
    }
}

#[test]
fn rejects_missing_ambiguous_and_ungranted_settings() {
    let source = Source::new("file-chooser", "file-chooser.json");
    let manifest = source.with_settings();
    source.write(&manifest, None);
    assert!(pack_directory(&source.root).is_err());
    source.write(&source.manifest, Some(SETTINGS));
    assert!(pack_directory(&source.root).is_err());
    for caps in [
        json!(["ui.file-chooser"]),
        json!(["ui.file-chooser", "settings.local", "settings.local"]),
        json!(["ui.file-chooser", "settings.local", "network"]),
        json!(["ui.layout.tabs", "settings.local"]),
    ] {
        let mut bad = manifest.clone();
        bad["capabilities"] = caps;
        source.write(&bad, Some(SETTINGS));
        assert!(pack_directory(&source.root).is_err());
    }
    let mut bad_path = manifest.clone();
    bad_path["settingsSchema"] = json!("../settings.schema.json");
    source.write(&bad_path, Some(SETTINGS));
    assert!(pack_directory(&source.root).is_err());
    let scalar =
        br#"{"schemaVersion":1,"fields":[{"id":"enabled","type":"boolean","default":true}]}"#;
    source.write(&manifest, Some(scalar));
    assert!(pack_directory(&source.root).is_err());
    let mut bad: Value = serde_json::from_slice(SETTINGS).unwrap();
    bad["groups"][0]["fields"][0]["default"] = json!("undeclared");
    source.write(&manifest, Some(&serde_json::to_vec(&bad).unwrap()));
    assert!(pack_directory(&source.root).is_err());
}

#[test]
fn chooser_inspection_returns_defaults_without_changing_policy_or_authority() {
    let source = Source::new("file-chooser", "file-chooser.json");
    let path = source.root.join("test.bmsdev");
    let inspect = || {
        let result = Command::new(env!("CARGO_BIN_EXE_bms"))
            .arg("chooser-policy")
            .arg(&path)
            .output()
            .unwrap();
        assert!(result.status.success());
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    source.write(&source.manifest, None);
    fs::write(&path, pack_directory(&source.root).unwrap()).unwrap();
    let original = inspect();
    assert!(original.get("settings").is_none());
    fs::remove_file(&path).unwrap();
    source.write(&source.with_settings(), Some(SETTINGS));
    fs::write(&path, pack_directory(&source.root).unwrap()).unwrap();
    let themed = inspect();
    assert_ne!(themed["sha256"], original["sha256"]);
    assert_eq!(themed["policy"], original["policy"]);
    assert_eq!(themed["settings"]["defaults"]["theme"], "system");
    assert_eq!(themed["settings"]["schema"]["schemaVersion"], 2);
    assert_eq!(themed["signature_verified"], false);
    assert_eq!(themed["activation_authorized"], false);
}
