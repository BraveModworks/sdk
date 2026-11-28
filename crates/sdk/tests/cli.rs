use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn run(args: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_bms"))
        .args(args)
        .output()
        .unwrap()
}
fn p(s: &str) -> &Path {
    Path::new(s)
}

#[test]
fn cli_author_workflow_and_file_rejection() {
    let base =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("sdk-cli-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let source = base.join("mod");
    fs::create_dir(&source).unwrap();
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout");
    for name in [
        "manifest.json",
        "layout.json",
        "settings.schema.json",
        "README.md",
    ] {
        fs::copy(example.join(name), source.join(name)).unwrap();
    }
    let output = base.join("a.bmsdev");
    let second = base.join("b.bmsdev");
    let scenario = example.join("../fixtures/compact-layout.json");
    let lint = || run(&[p("lint"), &source]);
    assert!(lint().status.success());
    assert!(run(&[
        p("test"),
        p("--host"),
        p("mock"),
        &source,
        p("--scenario"),
        &scenario
    ])
    .status
    .success());
    assert!(!run(&[p("test"), p("--host"), p("mock"), &source, &source])
        .status
        .success());
    assert!(run(&[p("pack"), &source, &output]).status.success());
    assert!(run(&[p("pack"), &source, &second]).status.success());
    let bytes = fs::read(&output).unwrap();
    assert_eq!(bytes, fs::read(&second).unwrap());
    assert!(run(&[p("verify"), &output]).status.success());
    let inspected = run(&[p("inspect"), &output]);
    assert!(inspected.status.success());
    let summary: serde_json::Value = serde_json::from_slice(&inspected.stdout).unwrap();
    use sha2::{Digest, Sha256};
    assert_eq!(summary["id"], "org.example.compact-layout");
    assert_eq!(summary["version"], "0.1.0");
    assert_eq!(summary["sha256"], format!("{:x}", Sha256::digest(&bytes)));
    assert_eq!(summary["signature_verified"], false);
    assert_eq!(summary["activation_authorized"], false);
    assert!(!run(&[p("pack"), &source, &output]).status.success());
    assert_eq!(bytes, fs::read(&output).unwrap());
    assert!(!run(&[p("pack"), &source, &source.join("in.bmsdev")])
        .status
        .success());
    assert!(!source.join("in.bmsdev").exists());
    let unknown = source.join("guest.wasm");
    fs::write(&unknown, b"not executable").unwrap();
    assert!(!lint().status.success());
    fs::remove_file(&unknown).unwrap();
    let readme = source.join("README.md");
    fs::write(&readme, vec![b'x'; 65537]).unwrap();
    assert!(!lint().status.success());
    fs::write(&readme, [255]).unwrap();
    assert!(!lint().status.success());
    fs::write(&output, b"invalid").unwrap();
    assert!(!run(&[p("verify"), &output]).status.success());
    assert!(!run(&[p("inspect"), &output]).status.success());
    // Remove only the files and directories created by this fixture.
    for name in [
        "manifest.json",
        "layout.json",
        "settings.schema.json",
        "README.md",
    ] {
        fs::remove_file(source.join(name)).unwrap();
    }
    fs::remove_dir(&source).unwrap();
    fs::remove_file(&output).unwrap();
    fs::remove_file(&second).unwrap();
    fs::remove_dir(&base).unwrap();
}

#[test]
fn chooser_policy_inspection_is_digest_bound_and_offline() {
    use sha2::{Digest, Sha256};
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sdk-chooser-cli-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let output = base.join("chooser.bmsdev");
    assert!(run(&[p("pack"), &examples.join("file-chooser"), &output])
        .status
        .success());
    let bytes = fs::read(&output).unwrap();
    let result = run(&[p("chooser-policy"), &output]);
    assert!(result.status.success());
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["sha256"], format!("{:x}", Sha256::digest(&bytes)));
    assert_eq!(data["schema_version"], 1);
    assert_eq!(data["signature_verified"], false);
    assert_eq!(data["activation_authorized"], false);
    let expected: serde_json::Value =
        serde_json::from_slice(&fs::read(examples.join("file-chooser/file-chooser.json")).unwrap())
            .unwrap();
    assert_eq!(data["policy"], expected);
    let tabs = base.join("tabs.bmsdev");
    assert!(run(&[p("pack"), &examples.join("compact-layout"), &tabs])
        .status
        .success());
    assert!(!run(&[p("chooser-policy"), &tabs]).status.success());
    fs::write(&output, b"invalid").unwrap();
    assert!(!run(&[p("chooser-policy"), &output]).status.success());
    fs::remove_file(output).unwrap();
    fs::remove_file(tabs).unwrap();
    fs::remove_dir(base).unwrap();
}

#[test]
fn toolbar_policy_inspection_is_digest_bound_and_offline() {
    use sha2::{Digest, Sha256};
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sdk-toolbar-cli-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let output = base.join("toolbar.bmsdev");
    assert!(
        run(&[p("pack"), &examples.join("toolbar-spacing"), &output])
            .status
            .success()
    );
    let bytes = fs::read(&output).unwrap();
    let result = run(&[p("toolbar-policy"), &output]);
    assert!(result.status.success());
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["sha256"], format!("{:x}", Sha256::digest(&bytes)));
    assert_eq!(data["schema_version"], 1);
    assert_eq!(data["signature_verified"], false);
    assert_eq!(data["activation_authorized"], false);
    let expected: serde_json::Value =
        serde_json::from_slice(&fs::read(examples.join("toolbar-spacing/toolbar.json")).unwrap())
            .unwrap();
    assert_eq!(data["policy"], expected);
    let tabs = base.join("tabs.bmsdev");
    assert!(run(&[p("pack"), &examples.join("compact-layout"), &tabs])
        .status
        .success());
    assert!(!run(&[p("toolbar-policy"), &tabs]).status.success());
    fs::write(&output, b"invalid").unwrap();
    assert!(!run(&[p("toolbar-policy"), &output]).status.success());
    fs::remove_file(output).unwrap();
    fs::remove_file(tabs).unwrap();
    fs::remove_dir(base).unwrap();
}
