use bms_sdk::{load_directory, project::ProjectKind, replay_file};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

fn read_text(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
        .replace("\r\n", "\n")
}

fn read_json(root: &Path, name: &str) -> Value {
    serde_json::from_str(&read_text(&root.join(name))).expect("invalid author metadata")
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field]
        .as_str()
        .expect("missing author contract string")
}

fn array<'a>(value: &'a Value, field: &str) -> &'a Vec<Value> {
    value[field]
        .as_array()
        .expect("missing author contract array")
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn localized(value: &Value) {
    for locale in ["en", "pt"] {
        let description = text(value, locale);
        assert!(!description.trim().is_empty() && description.len() <= 2000);
        assert!(!description.chars().any(char::is_control));
    }
}

fn cli_signatures() -> BTreeSet<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_bms")).output().unwrap();
    assert!(!output.status.success());
    let usage = String::from_utf8(output.stderr).unwrap();
    let usage = usage
        .trim()
        .strip_prefix("Usage: ")
        .expect("CLI usage missing");
    let mut signatures = BTreeSet::new();
    for command in usage.split(" | ") {
        if let Some(rest) = command.strip_prefix("bms <") {
            let (names, args) = rest.split_once('>').expect("invalid policy command usage");
            for name in names.split('|') {
                assert!(identifier(name), "invalid policy command");
                assert!(signatures.insert(format!("bms {name}{args}")));
            }
        } else {
            assert!(command.starts_with("bms "));
            assert!(signatures.insert(command.to_owned()));
        }
    }
    signatures
}

fn verify_commands(authoring: &Value) {
    let mut documented = BTreeSet::new();
    for command in array(authoring, "commands") {
        localized(command);
        assert!(documented.insert(text(command, "syntax").to_owned()));
    }
    assert_eq!(
        documented,
        cli_signatures(),
        "document every actual CLI usage in both locales"
    );
}

fn public_files(root: &Path, authoring: &Value) -> (Vec<Value>, Vec<String>) {
    let mut paths = BTreeSet::from(["schemas/LICENSE".to_owned(), "examples/LICENSE".to_owned()]);
    for schema in array(authoring, "schemas") {
        let name = schema.as_str().expect("invalid schema name");
        assert!(identifier(name));
        assert!(paths.insert(format!("schemas/{name}.schema.json")));
    }
    let mut covered = BTreeSet::new();
    let mut templates = Vec::new();
    for template in array(authoring, "templates") {
        let kind = text(template, "template");
        let folder = text(template, "folder");
        let payload = text(template, "payload");
        for value in [kind, folder, payload, text(template, "slug")] {
            assert!(identifier(value));
        }
        assert!(covered.insert(kind));
        let directory = format!("examples/{folder}");
        let manifest_path = format!("{directory}/manifest.json");
        let manifest = read_json(root, &manifest_path);
        assert_eq!(manifest["entry"]["path"], format!("{payload}.json"));
        let package = load_directory(&root.join(&directory)).expect("invalid documented example");
        assert!(package
            .capabilities()
            .iter()
            .any(|value| value == text(template, "capability")));
        let fixture = format!("examples/fixtures/{folder}.json");
        replay_file(&package, &root.join(&fixture)).expect("documented fixture must restore stock");
        paths.extend([
            manifest_path,
            format!("{directory}/{payload}.json"),
            fixture,
        ]);
        if let Some(settings) = manifest["settingsSchema"].as_str() {
            assert_eq!(settings, "settings.schema.json");
            paths.insert(format!("{directory}/{settings}"));
        }
        let mut item = template.clone();
        item["slot"] = manifest["slots"][0]["id"].clone();
        templates.push(item);
    }
    let actual: BTreeSet<_> = ProjectKind::ALL
        .into_iter()
        .map(ProjectKind::as_str)
        .collect();
    assert_eq!(covered, actual, "document every supported starter template");
    (templates, paths.into_iter().collect())
}

fn collect(root: &Path, directory: &str, extension: &str, paths: &mut BTreeSet<String>) {
    for entry in fs::read_dir(root.join(directory)).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            collect(root, &relative, extension, paths);
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == extension) {
            paths.insert(relative);
        }
    }
}

fn fingerprint(root: &Path, public: &[String]) -> String {
    // Normalize text checkout line endings so Windows and Linux agree.
    let mut paths: BTreeSet<String> = public.iter().cloned().collect();
    collect(root, "crates/sdk/src", "rs", &mut paths);
    collect(root, "schemas", "json", &mut paths);
    collect(root, "examples", "json", &mut paths);
    collect(root, "docs/mod-settings", "json", &mut paths);
    paths.extend(
        [
            "crates/sdk/Cargo.toml",
            "docs/sdk.md",
            "docs/declarative-sdk.md",
            "docs/interaction-policies.md",
            "docs/mod-settings/README.md",
            "crates/sdk/docs/authoring.json",
        ]
        .map(str::to_owned),
    );
    let mut digest = Sha256::new();
    for path in paths {
        let content = read_text(&root.join(&path));
        // Length framing avoids ambiguity between paths and content.
        digest.update((path.len() as u64).to_le_bytes());
        digest.update(path.as_bytes());
        digest.update((content.len() as u64).to_le_bytes());
        digest.update(content.as_bytes());
    }
    format!("{:x}", digest.finalize())
}

pub fn generate(root: &Path) -> Value {
    let authoring = read_json(root, "crates/sdk/docs/authoring.json");
    assert_eq!(authoring["schemaVersion"], 1);
    localized(&authoring["review"]);
    verify_commands(&authoring);
    let (templates, public) = public_files(root, &authoring);
    let files: Vec<_> = public
        .iter()
        .map(|path| {
            let content = read_text(&root.join(path));
            json!({"path": path, "sha256": format!("{:x}", Sha256::digest(content.as_bytes()))})
        })
        .collect();
    let schema = read_json(root, "schemas/manifest.schema.json");
    json!({
        "schemaVersion": 1,
        "sdkVersion": env!("CARGO_PKG_VERSION"),
        "sourceFingerprint": fingerprint(root, &public),
        "review": authoring["review"],
        "commands": authoring["commands"],
        "templates": templates,
        "capabilities": schema["properties"]["capabilities"]["items"]["enum"],
        "files": files,
    })
}
