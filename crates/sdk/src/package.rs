//! Bounded unsigned developer bundle; never an installer or a trust decision.
use super::{
    directory_names, invalid, read_bounded, validate_entry, PayloadKind, SdkError, ValidatedMod,
    MAX_JSON,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

const MAGIC_LEN: usize = 8;
const ABSENT: u32 = u32::MAX;
const FILES: [&str; 5] = [
    "manifest.json",
    "layout.json",
    "settings.schema.json",
    "README.md",
    "LICENSE",
];
const MAX_BUNDLE: usize = MAGIC_LEN + FILES.len() * (4 + MAX_JSON) + 32;

pub(super) struct PackageFiles {
    pub(super) entries: [Option<Vec<u8>>; 5],
    kind: PayloadKind,
}

impl PackageFiles {
    pub(super) fn validate(&self) -> Result<ValidatedMod, SdkError> {
        for bytes in self.entries.iter().flatten() {
            if bytes.len() > MAX_JSON || std::str::from_utf8(bytes).is_err() {
                return Err(invalid("package entries must be bounded UTF-8"));
            }
        }
        let manifest = self.entries[0]
            .as_deref()
            .ok_or_else(|| invalid("missing manifest"))?;
        let payload = self.entries[1]
            .as_deref()
            .ok_or_else(|| invalid("missing payload"))?;
        validate_entry(manifest, payload, self.entries[2].as_deref(), self.kind)
    }
}

pub(super) fn read_directory(root: &Path) -> Result<PackageFiles, SdkError> {
    let names = directory_names(root)?;
    let mut entries = [None, None, None, None, None];
    let kind = PayloadKind::from_names(&names)?;
    for (idx, original) in FILES.iter().enumerate() {
        let name = if idx == 1 { kind.path() } else { *original };
        if names.contains(name) {
            entries[idx] = Some(read_bounded(&root.join(name), MAX_JSON)?);
        }
    }
    Ok(PackageFiles { entries, kind })
}

/// Git on Windows can check text out with CRLF. Pack LF so one commit gives the
/// same bundle and digest on every system. Every entry is UTF-8 text.
fn portable_text(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len());
    for (index, &byte) in bytes.iter().enumerate() {
        if byte != b'\r' || bytes.get(index + 1) != Some(&b'\n') {
            text.push(byte);
        }
    }
    text
}

/// Identical source text produces identical output on every platform,
/// independent of line endings, file order or timestamps.
pub fn pack_directory(root: &Path) -> Result<Vec<u8>, SdkError> {
    let mut files = read_directory(root)?;
    for entry in files.entries.iter_mut().flatten() {
        *entry = portable_text(entry);
    }
    files.validate()?;
    let mut bundle = files.kind.magic().to_vec();
    for entry in files.entries {
        if let Some(bytes) = entry {
            bundle.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            bundle.extend_from_slice(&bytes);
        } else {
            bundle.extend_from_slice(&ABSENT.to_le_bytes());
        }
    }
    let digest = Sha256::digest(&bundle);
    bundle.extend_from_slice(&digest);
    Ok(bundle)
}

/// Verify structure, corruption checksum and semantics. This proves no authorship or trust.
pub fn verify_package(bytes: &[u8]) -> Result<ValidatedMod, SdkError> {
    if bytes.len() > MAX_BUNDLE || bytes.len() < MAGIC_LEN + 4 * FILES.len() + 32 {
        return Err(invalid("invalid unsigned developer bundle header or size"));
    }
    let kind = PayloadKind::from_magic(bytes)?;
    let (payload, digest) = bytes.split_at(bytes.len() - 32);
    if Sha256::digest(payload).as_slice() != digest {
        return Err(invalid("developer bundle checksum mismatch"));
    }
    let mut rest = &payload[MAGIC_LEN..];
    let mut entries = [None, None, None, None, None];
    for entry in &mut entries {
        let (length, remaining) = rest
            .split_at_checked(4)
            .ok_or_else(|| invalid("truncated bundle length"))?;
        rest = remaining;
        let length = u32::from_le_bytes(length.try_into().expect("four-byte slice"));
        if length == ABSENT {
            continue;
        }
        if length as usize > MAX_JSON {
            return Err(invalid("oversized developer bundle entry"));
        }
        let (data, remaining) = rest
            .split_at_checked(length as usize)
            .ok_or_else(|| invalid("truncated bundle entry"))?;
        *entry = Some(data.to_vec());
        rest = remaining;
    }
    if !rest.is_empty() {
        return Err(invalid("unexpected trailing bundle data"));
    }
    PackageFiles { entries, kind }.validate()
}

/// Create an explicitly chosen new output. Never overwrite an existing file.
pub fn write_package(root: &Path, output: &Path) -> Result<(), SdkError> {
    let bundle = pack_directory(root)?;
    let source = fs::canonicalize(root).map_err(|_| invalid("cannot resolve package root"))?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent).map_err(|_| invalid("cannot resolve output parent"))?;
    if parent.starts_with(&source) {
        return Err(invalid("output must be outside the package directory"));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|_| {
            invalid("cannot create new output file; existing files are not overwritten")
        })?;
    file.write_all(&bundle)
        .and_then(|_| file.sync_all())
        .map_err(|_| invalid("cannot finish bundle; incomplete output must not be used"))
}

pub(super) fn read_bundle(path: &Path) -> Result<Vec<u8>, SdkError> {
    read_bounded(path, MAX_BUNDLE)
}

/// Inspect and hash the same bounded bytes. This is structural validation,
/// not signature verification, installation, or authorization.
pub fn inspect_file(path: &Path) -> Result<(ValidatedMod, String), SdkError> {
    let bytes = read_bundle(path)?;
    let package = verify_package(&bytes)?;
    Ok((package, format!("{:x}", Sha256::digest(&bytes))))
}
