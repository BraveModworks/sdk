//! Syntax of a host-owned image reference. This is never a filesystem path.
use serde_json::Value;

/// Extract the content digest from a stored reference. Syntactic validation
/// alone does not prove resource existence, ownership or authorization.
pub fn image_reference_digest(value: &Value) -> Option<&str> {
    let digest = value.as_str()?.strip_prefix("image:")?;
    (digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then_some(digest)
}
