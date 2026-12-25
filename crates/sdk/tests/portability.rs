//! One package must work on every platform: same bytes, same digest, no
//! per-system variants. CI runs this file on Windows and Linux.
use bms_sdk::{inspect_file, load_directory, pack_directory, verify_package, Platform};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

/// A fresh directory for one test, removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "sdk-portability-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EXAMPLES: [&str; 11] = [
    "chooser-presets",
    "chrome-commands",
    "chrome-theme",
    "command-presets",
    "compact-layout",
    "file-chooser",
    "reading-sidebar",
    "sidebar-presets",
    "theme-presets",
    "toolbar-presets",
    "toolbar-spacing",
];

const MANIFEST: &str = concat!(
    "{\n",
    "  \"schemaVersion\": 1,\n",
    "  \"id\": \"github.repository.r123\",\n",
    "  \"name\": \"Portable\",\n",
    "  \"version\": \"1.0.0\",\n",
    "  \"sdk\": \">=0.1.0 <0.2.0\",\n",
    "  \"entry\": {\"kind\": \"declarative\", \"path\": \"layout.json\"},\n",
    "  \"capabilities\": [\"ui.layout.tabs\"],\n",
    "  \"slots\": [{\"id\": \"tab-strip\", \"mode\": \"exclusive\"}],\n",
    "  \"license\": \"MIT\"\n",
    "}\n",
);
const LAYOUT: &str = "{\n  \"tabHeightPx\": 32,\n  \"tabGapPx\": 2\n}\n";
const README: &str = "# Portable\n\nOne package.\n";
/// Changing this value changes the bundle digest for existing mods.
const DIGEST: &str = "53643700310cc6297dc15dd7138ca78c4dd546283de020b7c70ec64060a62dac";

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn package(files: &[(&str, String)]) -> Scratch {
    let dir = Scratch::new();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

fn portable(newline: &str) -> Scratch {
    package(
        &[
            ("manifest.json", MANIFEST),
            ("layout.json", LAYOUT),
            ("README.md", README),
        ]
        .map(|(name, text)| (name, text.replace('\n', newline))),
    )
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn windows_and_linux_checkouts_give_the_same_known_digest() {
    for newline in ["\n", "\r\n"] {
        let source = portable(newline);
        let bundle = pack_directory(source.path()).unwrap();
        assert_eq!(sha256(&bundle), DIGEST);
        verify_package(&bundle).unwrap();
        // Packing never edits the author's files.
        assert_eq!(
            fs::read_to_string(source.path().join("README.md")).unwrap(),
            README.replace('\n', newline)
        );
    }
}

#[test]
fn every_example_packs_identically_from_a_crlf_checkout() {
    for name in EXAMPLES {
        let source = example(name);
        let copy = Scratch::new();
        for entry in fs::read_dir(&source).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            fs::write(
                copy.path().join(path.file_name().unwrap()),
                text.replace('\n', "\r\n"),
            )
            .unwrap();
        }
        assert_eq!(
            pack_directory(&source).unwrap(),
            pack_directory(copy.path()).unwrap(),
            "{name}"
        );
        assert_eq!(
            load_directory(&source).unwrap().platforms(),
            Platform::ALL,
            "{name}"
        );
    }
}

#[test]
fn a_lone_carriage_return_is_kept() {
    let source = portable("\n");
    fs::write(source.path().join("README.md"), "a\rb\r\nc\r\r\n\r").unwrap();
    let bundle = pack_directory(source.path()).unwrap();
    assert!(bundle.windows(8).any(|part| part == b"a\rb\nc\r\n\r"));
}

#[test]
fn bundles_packed_with_crlf_by_older_sdks_still_verify() {
    // The pre-normalization encoding: magic, five length-prefixed entries, checksum.
    let mut bundle = b"BMSDEV01".to_vec();
    for entry in [Some(MANIFEST), Some(LAYOUT), None, Some(README), None] {
        match entry.map(|text| text.replace('\n', "\r\n")) {
            Some(text) => {
                bundle.extend_from_slice(&(text.len() as u32).to_le_bytes());
                bundle.extend_from_slice(text.as_bytes());
            }
            None => bundle.extend_from_slice(&u32::MAX.to_le_bytes()),
        }
    }
    let checksum = Sha256::digest(&bundle);
    bundle.extend_from_slice(&checksum);
    assert_eq!(
        verify_package(&bundle).unwrap().id(),
        "github.repository.r123"
    );
}

#[test]
fn a_manifest_cannot_split_a_mod_by_platform() {
    for field in ["platform", "platforms", "os", "targets"] {
        let manifest =
            MANIFEST.replacen("{\n", &format!("{{\n  \"{field}\": [\"linux-x64\"],\n"), 1);
        let source = package(&[
            ("manifest.json", manifest),
            ("layout.json", LAYOUT.to_owned()),
        ]);
        assert!(load_directory(source.path()).is_err(), "{field}");
    }
}

#[test]
fn listing_schema_and_sdk_name_the_same_platforms() {
    let schema: serde_json::Value = serde_json::from_slice(
        &fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/mod-listing.schema.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let listed = &schema["properties"]["compatibility"]["properties"]["platforms"]["items"]["enum"];
    assert_eq!(listed, &serde_json::to_value(Platform::ALL).unwrap());
    for platform in Platform::ALL {
        assert_eq!(Platform::from_id(platform.id()), Some(platform));
        assert_eq!(serde_json::to_value(platform).unwrap(), platform.id());
    }
    assert_eq!(Platform::from_id("macos-arm64"), None);
}

#[test]
fn only_system_specific_font_defaults_get_a_note() {
    let manifest = MANIFEST
        .replace(
            "[\"ui.layout.tabs\"]",
            "[\"ui.layout.tabs\", \"settings.local\"]",
        )
        .replace(
            "  \"license\"",
            "  \"settingsSchema\": \"settings.schema.json\",\n  \"license\"",
        );
    for (font, missing) in [
        ("Segoe UI", Some("Linux")),
        ("consolas", Some("Linux")),
        ("Cantarell", Some("Windows")),
        ("Inter", None),
    ] {
        let settings = format!(
            r#"{{"schemaVersion":2,"groups":[{{"label":"Look","fields":[
                {{"key":"font","type":"select","label":"Font","source":"fonts","default":"{font}"}},
                {{"key":"title","type":"text","label":"Title","max":40,"default":"Segoe UI"}}
            ]}}]}}"#
        );
        let source = package(&[
            ("manifest.json", manifest.clone()),
            ("layout.json", LAYOUT.to_owned()),
            ("settings.schema.json", settings),
        ]);
        let notes = load_directory(source.path()).unwrap().portability_notes();
        match missing {
            Some(system) => {
                assert_eq!(notes.len(), 1, "{font}");
                assert!(notes[0].contains("\"font\"") && notes[0].contains(system));
            }
            None => assert!(notes.is_empty(), "{font}"),
        }
    }
}

#[test]
fn cli_reports_one_package_for_every_platform() {
    let bms = |args: &[&Path]| {
        let output = Command::new(env!("CARGO_BIN_EXE_bms"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let source = portable("\r\n");
    let lint = bms(&[Path::new("lint"), source.path()]);
    assert!(lint.contains("One package for: windows-x64, linux-x64"));
    let out = Scratch::new();
    let bundle = out.path().join("mod.bmsdev");
    bms(&[Path::new("pack"), source.path(), &bundle]);
    let summary: serde_json::Value =
        serde_json::from_str(&bms(&[Path::new("inspect"), &bundle])).unwrap();
    assert_eq!(
        summary["platforms"],
        serde_json::json!(["windows-x64", "linux-x64"])
    );
    assert_eq!(summary["sha256"], DIGEST);
    assert_eq!(inspect_file(&bundle).unwrap().1, DIGEST);
}
