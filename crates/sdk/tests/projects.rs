use bms_sdk::{
    load_directory, pack_directory,
    project::{create_project, ProjectKind, ProjectSpec},
    project_document::{read_document, save_document, ProjectDocument},
    verify_package, write_package, MockHost,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "author-project-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // The test owns this exclusively created fixture directory.
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn spec(kind: ProjectKind) -> ProjectSpec {
    ProjectSpec {
        kind,
        id: "github.repository.r123456".into(),
        name: "Author project".into(),
        version: "0.1.0".into(),
        license: "MIT".into(),
    }
}

#[test]
fn every_starter_validates_edits_packs_and_replays_in_mock() {
    let fixture = Fixture::new();
    for kind in ProjectKind::ALL {
        let root = fixture.0.join(kind.as_str());
        assert_eq!(kind.as_str().parse::<ProjectKind>().unwrap(), kind);
        let input = spec(kind);
        let created = create_project(&root, &input).unwrap();
        assert_eq!(created.id(), input.id);
        assert_eq!(created.version().to_string(), input.version);
        assert_eq!(load_directory(&root).unwrap(), created);
        let initial = pack_directory(&root).unwrap();

        let manifest_path = root.join("manifest.json");
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
        manifest["version"] = "0.2.0".into();
        fs::write(manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let edited = pack_directory(&root).unwrap();
        assert_ne!(initial, edited);
        assert_eq!(edited, pack_directory(&root).unwrap());
        let package = verify_package(&edited).unwrap();
        assert_eq!(package.version().to_string(), "0.2.0");
        let mut mock = MockHost::default();
        mock.enable(package).unwrap();
        mock.disable(&input.id).unwrap();
        assert!(mock.is_stock());
    }
}

#[test]
fn github_repository_identity_round_trips_through_an_author_package() {
    let fixture = Fixture::new();
    let root = fixture.0.join("github-project");
    let mut input = spec(ProjectKind::TabStrip);
    input.id = "github.repository.r123456".into();
    let created = create_project(&root, &input).unwrap();
    assert_eq!(created.id(), input.id);
    let packed = pack_directory(&root).unwrap();
    let verified = verify_package(&packed).unwrap();
    assert_eq!(verified.id(), input.id);
    assert!(bms_sdk::github_repository::matches_repository_id(
        verified.id(),
        123456
    ));
    assert!(!bms_sdk::github_repository::matches_repository_id(
        verified.id(),
        654321
    ));
}

#[test]
fn invalid_metadata_and_unsupported_paths_do_not_create_projects() {
    let fixture = Fixture::new();
    let root = fixture.0.join("project");
    let mut input = spec(ProjectKind::TabStrip);
    for id in [
        "../wrong",
        "org.example.author-project",
        "github.repository.r0",
        "github.repository.r0123",
        "github.repository.r123x",
        "github.repository.r9007199254740992",
    ] {
        input.id = id.into();
        assert!(create_project(&root, &input).is_err(), "{id}");
        assert!(!root.exists());
    }
    input = spec(ProjectKind::Theme);
    input.version = "0.1.0-alpha".into();
    assert!(create_project(&root, &input).is_err());
    assert!(!root.exists());
    input = spec(ProjectKind::Theme);
    input.license = "invalid license".into();
    assert!(create_project(&root, &input).is_err());
    assert!(!root.exists());
    input = spec(ProjectKind::Theme);
    assert!(create_project(Path::new("relative-project"), &input).is_err());
    assert!(create_project(&fixture.0.join("missing/project"), &input).is_err());
    assert!(create_project(&fixture.0.join("..").join("project"), &input).is_err());
    assert!("blank".parse::<ProjectKind>().is_err());
    assert!(!root.exists());
}

#[test]
fn existing_directories_are_never_modified() {
    let fixture = Fixture::new();
    let root = fixture.0.join("project");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("manifest.json"), b"existing bytes").unwrap();
    assert!(create_project(&root, &spec(ProjectKind::TabStrip)).is_err());
    assert_eq!(
        fs::read(root.join("manifest.json")).unwrap(),
        b"existing bytes"
    );
    assert!(!root.join("layout.json").exists());
}

#[cfg(unix)]
#[test]
fn refuses_linked_parent_without_writing_through_it() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    let real = fixture.0.join("real");
    fs::create_dir(&real).unwrap();
    let alias = fixture.0.join("alias");
    symlink(&real, &alias).unwrap();
    assert!(create_project(&alias.join("project"), &spec(ProjectKind::Commands)).is_err());
    assert!(!real.join("project").exists());
}

#[test]
fn cli_rejects_manual_identity_and_preserves_offline_pack_workflow() {
    let fixture = Fixture::new();
    let root = fixture.0.join("new project");
    let output = fixture.0.join("mod.bmsdev");
    let cli = env!("CARGO_BIN_EXE_bms");
    for id in ["org.example.cli-project", "github.repository.r123456"] {
        let init = Command::new(cli)
            .args(["init", "toolbar"])
            .arg(&root)
            .args([id, "CLI project", "MIT"])
            .output()
            .unwrap();
        assert!(!init.status.success());
        assert!(String::from_utf8_lossy(&init.stderr).contains("GitHub repository"));
        assert!(!root.exists());
        let lookup = Command::new(cli)
            .args(["repository-id", id])
            .output()
            .unwrap();
        assert!(!lookup.status.success());
        assert!(lookup.stdout.is_empty());
    }
    // Synthetic resolved identity: no network dependency in this fixture.
    create_project(&root, &spec(ProjectKind::Toolbar)).unwrap();
    assert!(Command::new(cli)
        .arg("lint")
        .arg(&root)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(cli)
        .arg("pack")
        .arg(&root)
        .arg(&output)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(cli)
        .arg("verify")
        .arg(&output)
        .status()
        .unwrap()
        .success());
    assert_eq!(
        verify_package(&fs::read(output).unwrap()).unwrap().id(),
        "github.repository.r123456"
    );
}

#[test]
fn legacy_existing_project_still_lints_and_packs_offline() {
    let fixture = Fixture::new();
    let root = fixture.0.join("legacy-project");
    let output = fixture.0.join("legacy.bmsdev");
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout");
    fs::create_dir(&root).unwrap();
    for name in ["manifest.json", "layout.json", "settings.schema.json"] {
        fs::copy(example.join(name), root.join(name)).unwrap();
    }
    let cli = env!("CARGO_BIN_EXE_bms");
    assert!(Command::new(cli)
        .arg("lint")
        .arg(&root)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(cli)
        .arg("pack")
        .arg(&root)
        .arg(&output)
        .status()
        .unwrap()
        .success());
    let packed = fs::read(output).unwrap();
    assert_eq!(packed, pack_directory(&root).unwrap());
    assert_eq!(
        verify_package(&packed).unwrap().id(),
        "org.example.compact-layout"
    );
}

#[test]
fn studio_round_trip_validates_edits_and_exports_the_exact_bundle() {
    let workspace = Fixture::new();
    let root = workspace.0.join("project");
    create_project(
        &root,
        &ProjectSpec {
            kind: ProjectKind::TabStrip,
            id: "github.repository.r123456".into(),
            name: "Starter project".into(),
            version: "0.1.0".into(),
            license: "MIT".into(),
        },
    )
    .unwrap();

    let kind = ProjectDocument::Manifest;
    let original = read_document(&root, kind).unwrap();
    let invalid = original.text.replace("ui.layout.tabs", "ui.sidebar");
    assert!(save_document(&root, kind, &original.revision, &invalid).is_err());
    assert_eq!(read_document(&root, kind).unwrap(), original);

    let edited = original.text.replace("Starter project", "Edited project");
    let saved = save_document(&root, kind, &original.revision, &edited).unwrap();
    assert_eq!(saved.name(), "Edited project");
    assert!(save_document(&root, kind, &original.revision, &original.text).is_err());
    assert_eq!(read_document(&root, kind).unwrap().text, edited);

    let output = workspace.0.join("candidate.bmsdev");
    write_package(&root, &output).unwrap();
    let bytes = fs::read(&output).unwrap();
    assert_eq!(bytes, pack_directory(&root).unwrap());
    assert_eq!(verify_package(&bytes).unwrap().name(), saved.name());
    assert!(write_package(&root, &output).is_err());
    assert!(write_package(&root, &root.join("inside.bmsdev")).is_err());
}
