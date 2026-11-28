use bms_sdk::{
    load_directory, pack_directory, replay_fixture, verify_package, MockHost, SettingValue,
};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/compact-layout")
}

fn resign(payload: &[u8]) -> Vec<u8> {
    let mut bytes = payload.to_vec();
    bytes.extend_from_slice(&Sha256::digest(payload));
    bytes
}

#[test]
fn pack_is_deterministic_and_roundtrips() {
    let bytes = pack_directory(&example()).unwrap();
    assert_eq!(bytes, pack_directory(&example()).unwrap());
    assert_eq!(
        verify_package(&bytes).unwrap(),
        load_directory(&example()).unwrap()
    );
    assert!(bytes.windows(9).any(|w| w == b"# Compact"));
}

#[test]
fn detects_tampering_and_every_truncated_prefix() {
    let bytes = pack_directory(&example()).unwrap();
    for n in 0..bytes.len() {
        assert!(verify_package(&bytes[..n]).is_err(), "prefix {n}");
    }
    let mut changed = bytes;
    changed[20] ^= 1;
    assert!(verify_package(&changed).is_err());
}

#[test]
fn checks_structure_even_with_a_recomputed_checksum() {
    let bytes = pack_directory(&example()).unwrap();
    let payload = &bytes[..bytes.len() - 32];
    let mut trailing = payload.to_vec();
    trailing.push(0);
    assert!(verify_package(&resign(&trailing)).is_err());
    let mut oversized = payload.to_vec();
    oversized[8..12].copy_from_slice(&65537_u32.to_le_bytes());
    assert!(verify_package(&resign(&oversized)).is_err());
    let mut missing = payload.to_vec();
    missing[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(verify_package(&resign(&missing)).is_err());
    let mut invalid_utf8 = payload.to_vec();
    invalid_utf8[12] = 255;
    assert!(verify_package(&resign(&invalid_utf8)).is_err());
    let mut bad_manifest = payload.to_vec();
    bad_manifest[12] = b'[';
    assert!(verify_package(&resign(&bad_manifest)).is_err());
}

#[test]
fn mock_settings_enforce_scope_type_bounds_and_reset() {
    let package = load_directory(&example()).unwrap();
    let id = package.id().to_owned();
    let mut host = MockHost::default();
    assert!(host.setting(&id, "gap").is_err());
    host.enable(package.clone()).unwrap();
    assert_eq!(host.setting(&id, "gap").unwrap(), SettingValue::Integer(2));
    assert!(host
        .set_setting("other", "gap", SettingValue::Integer(4))
        .is_err());
    assert!(host
        .set_setting(&id, "unknown", SettingValue::Integer(4))
        .is_err());
    assert!(host
        .set_setting(&id, "gap", SettingValue::Boolean(false))
        .is_err());
    assert!(host
        .set_setting(&id, "gap", SettingValue::Integer(9))
        .is_err());
    assert_eq!(host.setting(&id, "gap").unwrap(), SettingValue::Integer(2));
    host.set_setting(&id, "gap", SettingValue::Integer(8))
        .unwrap();
    assert_eq!(host.setting(&id, "gap").unwrap(), SettingValue::Integer(8));
    host.disable(&id).unwrap();
    assert!(host.setting(&id, "gap").is_err());
    host.enable(package).unwrap();
    assert_eq!(host.setting(&id, "gap").unwrap(), SettingValue::Integer(2));
}

#[test]
fn fixture_replays_deterministically() {
    let package = load_directory(&example()).unwrap();
    let bytes = include_bytes!("../../../examples/fixtures/compact-layout.json");
    assert_eq!(replay_fixture(&package, bytes).unwrap(), 12);
    assert_eq!(replay_fixture(&package, bytes).unwrap(), 12);
}

#[test]
fn fixture_rejects_bad_transitions_assertions_and_unknown_fields() {
    let package = load_directory(&example()).unwrap();
    for bytes in [
        br#"{"schemaVersion":1,"steps":[{"op":"enable"}]}"#.as_slice(),
        br#"{"schemaVersion":1,"steps":[{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable"},{"op":"enable"},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable"},{"op":"set","key":"gap","value":99},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable"},{"op":"assertSetting","key":"gap","value":99},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable"},{"op":"assertLayout","layout":{"tabHeightPx":40,"tabGapPx":4}},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable","extra":1},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"enable"},{"op":"set","key":"gap","value":3,"extra":1},{"op":"disable"}]}"#,
        br#"{"schemaVersion":1,"steps":[{"op":"execute"},{"op":"disable"}]}"#,
        br#"{"schemaVersion":2,"steps":[{"op":"enable"},{"op":"disable"}]}"#,
    ] {
        assert!(replay_fixture(&package,bytes).is_err(), "{}",String::from_utf8_lossy(bytes));
    }
    assert!(replay_fixture(&package, &vec![b' '; 65537]).is_err());
}
