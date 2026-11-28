//! Edits the SDK's fixed project documents without accepting a filename.
use super::{
    invalid, is_link, package::read_directory, read_bounded, SdkError, ValidatedMod, MAX_JSON,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_WRITE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectDocument {
    Manifest,
    Settings,
}

impl ProjectDocument {
    fn file(self) -> (usize, &'static str) {
        match self {
            Self::Manifest => (0, "manifest.json"),
            Self::Settings => (2, "settings.schema.json"),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct DocumentSnapshot {
    pub text: String,
    pub revision: String,
}

fn editable_root(root: &Path) -> Result<(), SdkError> {
    if !root.is_absolute()
        || root
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(invalid("expected an absolute Studio project directory"));
    }
    for path in root.ancestors() {
        let info =
            fs::symlink_metadata(path).map_err(|_| invalid("cannot inspect project folder"))?;
        if !info.is_dir() || is_link(&info) {
            return Err(invalid(
                "project folder must not traverse links or reparse points",
            ));
        }
    }
    Ok(())
}

fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Revalidate a project after checking its complete native-selected directory path.
pub fn inspect_project(root: &Path) -> Result<ValidatedMod, SdkError> {
    editable_root(root)?;
    super::load_directory(root)
}

/// Load a bounded, existing document even if its JSON needs repair.
pub fn read_document(root: &Path, kind: ProjectDocument) -> Result<DocumentSnapshot, SdkError> {
    editable_root(root)?;
    let bytes = read_bounded(&root.join(kind.file().1), MAX_JSON)?;
    let revision = revision(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| invalid("project document is not UTF-8"))?;
    Ok(DocumentSnapshot { text, revision })
}

/// Validate the entire package with the proposed document before replacing it.
/// The local host serializes edits. External editors can invalidate a revision.
pub fn save_document(
    root: &Path,
    kind: ProjectDocument,
    expected_revision: &str,
    text: &str,
) -> Result<ValidatedMod, SdkError> {
    editable_root(root)?;
    if text.len() > MAX_JSON {
        return Err(invalid("project document exceeds 64 KiB"));
    }
    let (slot, file) = kind.file();
    let mut package = read_directory(root)?;
    let old = package.entries[slot]
        .as_deref()
        .ok_or_else(|| invalid("project document is absent"))?;
    if revision(old) != expected_revision {
        return Err(invalid("project document changed; reload before saving"));
    }
    let output = root.join(file);
    if old == text.as_bytes() {
        return package.validate();
    }
    package.entries[slot] = Some(text.as_bytes().to_vec());
    let validated = package.validate()?;
    if revision(&read_bounded(&output, MAX_JSON)?) != expected_revision {
        return Err(invalid("project document changed; reload before saving"));
    }
    replace_document(root, &output, text.as_bytes())?;
    Ok(validated)
}

fn replace_document(root: &Path, output: &Path, bytes: &[u8]) -> Result<(), SdkError> {
    let staged = root.join(format!(
        ".studio-edit-{}-{}",
        std::process::id(),
        NEXT_WRITE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)
        .map_err(|_| invalid("cannot stage project document"))?;
    let written = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if written.and_then(|()| fs::rename(&staged, output)).is_err() {
        let _ = fs::remove_file(&staged);
        return Err(invalid("cannot replace project document"));
    }
    Ok(())
}
