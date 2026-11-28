use bms_sdk::file_chooser::{Choice, ChooserSession, Decision, Mode, Request, Scope, Start, Token};
use bms_sdk::{
    load_directory, pack_directory, replay_fixture, validate_file_chooser, verify_package,
    MockHost, STOCK_LAYOUT,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

const MANIFEST: &[u8] = include_bytes!("../../../examples/file-chooser/manifest.json");
const POLICY: &[u8] = include_bytes!("../../../examples/file-chooser/file-chooser.json");

fn policy() -> bms_sdk::file_chooser::FileChooserPolicy {
    validate_file_chooser(MANIFEST, POLICY)
        .unwrap()
        .file_chooser()
        .unwrap()
}

fn request(id: u64) -> Request {
    Request {
        scope: Scope {
            profile: 1,
            window: 2,
            frame: 3,
            document: 4,
        },
        native_request: id,
        mode: Mode::SingleFile,
        private: false,
        user_gesture: true,
    }
}

fn opened(start: Start) -> Token {
    match start {
        Start::Open {
            token,
            superseded: None,
        } => token,
        _ => panic!("expected first open"),
    }
}

#[test]
fn strict_policy_and_manifest() {
    let package = validate_file_chooser(MANIFEST, POLICY).unwrap();
    assert_eq!(package.layout(), STOCK_LAYOUT);
    assert!(!package.has_rows());
    assert!(!package.has_settings());
    let original: Value = serde_json::from_slice(MANIFEST).unwrap();
    for (key, value) in [
        ("capabilities", json!(["ui.layout.tabs", "ui.file-chooser"])),
        (
            "capabilities",
            json!(["ui.file-chooser", "ui.file-chooser"]),
        ),
        ("slots", json!([{"id":"tab-strip","mode":"exclusive"}])),
        (
            "entry",
            json!({"kind":"declarative","path":"../file-chooser.json"}),
        ),
        ("settingsSchema", json!("settings.schema.json")),
    ] {
        let mut manifest = original.clone();
        manifest[key] = value;
        assert!(validate_file_chooser(manifest.to_string().as_bytes(), POLICY).is_err());
    }
    let original: Value = serde_json::from_slice(POLICY).unwrap();
    for (key, value) in [
        ("schemaVersion", json!(2)),
        ("maxRecentSuggestions", json!(25)),
        ("maxRecentSuggestions", json!(0)),
        ("showRecentDownloads", json!(false)),
        ("clipboardPath", json!("synthetic")),
        ("allowPrivate", json!(true)),
    ] {
        let mut policy = original.clone();
        policy[key] = value;
        assert!(validate_file_chooser(MANIFEST, policy.to_string().as_bytes()).is_err());
    }
    assert!(validate_file_chooser(MANIFEST, br#"{"schemaVersion":1,"showRecentDownloads":false,"offerClipboardImages":false,"offerCopiedFiles":false,"maxRecentSuggestions":0}"#).is_err());
    assert!(validate_file_chooser(MANIFEST, br#"{"schemaVersion":1,"showRecentDownloads":true,"offerClipboardImages":true,"offerCopiedFiles":true,"maxRecentSuggestions":24,"maxRecentSuggestions":1}"#).is_err());
}

#[test]
fn separate_package_format_and_mock_lifecycle() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/file-chooser");
    let package = load_directory(&root).unwrap();
    let bytes = pack_directory(&root).unwrap();
    assert_eq!(&bytes[..8], b"BMSDEV02");
    assert_eq!(bytes, pack_directory(&root).unwrap());
    assert_eq!(verify_package(&bytes).unwrap(), package);
    let mut spoofed = bytes.clone();
    spoofed[..8].copy_from_slice(b"BMSDEV01");
    let end = spoofed.len() - 32;
    let digest = Sha256::digest(&spoofed[..end]);
    spoofed[end..].copy_from_slice(&digest);
    assert!(verify_package(&spoofed).is_err());
    let old = pack_directory(&root.join("../compact-layout")).unwrap();
    assert_eq!(&old[..8], b"BMSDEV01");
    let mut spoofed = old;
    spoofed[..8].copy_from_slice(b"BMSDEV02");
    let end = spoofed.len() - 32;
    let digest = Sha256::digest(&spoofed[..end]);
    spoofed[end..].copy_from_slice(&digest);
    assert!(verify_package(&spoofed).is_err());
    let mut host = MockHost::default();
    host.enable(package.clone()).unwrap();
    assert_eq!(host.file_chooser(), package.file_chooser());
    assert_eq!(host.layout(), STOCK_LAYOUT);
    host.disable(package.id()).unwrap();
    assert_eq!(host.file_chooser(), None);
    assert_eq!(
        replay_fixture(
            &package,
            include_bytes!("../../../examples/fixtures/file-chooser.json")
        )
        .unwrap(),
        6
    );
}

#[test]
fn consent_scope_and_stock_modes() {
    assert!(ChooserSession::new(policy(), 1, 2, false).is_err());
    let mut session = ChooserSession::new(policy(), 1, 2, true).unwrap();
    for r in [
        Request {
            user_gesture: false,
            ..request(1)
        },
        Request {
            scope: Scope {
                profile: 9,
                ..request(1).scope
            },
            ..request(1)
        },
        Request {
            scope: Scope {
                window: 9,
                ..request(1).scope
            },
            ..request(1)
        },
    ] {
        assert_eq!(session.begin(r).unwrap(), Start::Stock { superseded: None });
    }
    for r in [
        Request {
            private: true,
            ..request(1)
        },
        Request {
            mode: Mode::Directory,
            ..request(2)
        },
        Request {
            mode: Mode::SaveAs,
            ..request(3)
        },
    ] {
        assert_eq!(session.begin(r).unwrap(), Start::Stock { superseded: None });
    }
    let token = opened(session.begin(request(4)).unwrap());
    assert_eq!(session.begin(request(4)).unwrap(), Start::Existing(token));
    assert_eq!(
        session
            .begin(Request {
                mode: Mode::Directory,
                ..request(5)
            })
            .unwrap(),
        Start::Stock {
            superseded: Some(token)
        }
    );
    assert!(session
        .complete(token, request(4).scope, Choice::ClipboardImage)
        .is_err());
    assert!(session.begin(request(4)).is_err());
}

#[test]
fn latest_generation_and_exact_scope_only() {
    let mut s = ChooserSession::new(policy(), 1, 2, true).unwrap();
    let first = opened(s.begin(request(1)).unwrap());
    for _ in 0..100 {
        assert_eq!(s.begin(request(1)).unwrap(), Start::Existing(first));
    }
    let second_request = Request {
        scope: Scope {
            document: 5,
            ..request(2).scope
        },
        mode: Mode::MultipleFiles,
        ..request(2)
    };
    let second = match s.begin(second_request).unwrap() {
        Start::Open {
            token,
            superseded: Some(old),
        } => {
            assert_eq!(old, first);
            token
        }
        _ => panic!("expected replacement"),
    };
    assert!(s
        .complete(first, request(1).scope, Choice::ClipboardImage)
        .is_err());
    assert!(s
        .complete(second, request(1).scope, Choice::ClipboardImage)
        .is_err());
    assert_eq!(s.invalidate(request(1).scope), None);
    assert!(s
        .complete(second, second_request.scope, Choice::Recent { count: 17 })
        .is_err());
    assert_eq!(
        s.complete(second, second_request.scope, Choice::Recent { count: 16 })
            .unwrap(),
        Decision::Recent { count: 16 }
    );
    assert!(s
        .complete(second, second_request.scope, Choice::Cancel)
        .is_err());
    assert!(s.begin(second_request).is_err());
}

#[test]
fn sources_limits_invalidation_and_revoke() {
    let p = bms_sdk::file_chooser::FileChooserPolicy {
        show_recent_downloads: false,
        max_recent_suggestions: 0,
        offer_clipboard_images: false,
        ..policy()
    };
    let mut s = ChooserSession::new(p, 1, 2, true).unwrap();
    let token = opened(s.begin(request(1)).unwrap());
    assert!(s
        .complete(token, request(1).scope, Choice::Recent { count: 1 })
        .is_err());
    assert!(s
        .complete(token, request(1).scope, Choice::ClipboardImage)
        .is_err());
    assert!(s
        .complete(token, request(1).scope, Choice::CopiedFiles { count: 2 })
        .is_err());
    assert!(s
        .complete(token, request(1).scope, Choice::CopiedFiles { count: 0 })
        .is_err());
    assert_eq!(
        s.complete(token, request(1).scope, Choice::BrowseStock)
            .unwrap(),
        Decision::BrowseStock
    );
    let token = opened(s.begin(request(2)).unwrap());
    assert_eq!(s.invalidate(request(2).scope), Some(token));
    assert_eq!(s.invalidate(request(2).scope), None);
    assert!(s.complete(token, request(2).scope, Choice::Cancel).is_err());
    let token = opened(s.begin(request(3)).unwrap());
    assert_eq!(s.revoke(), Some(token));
    assert_eq!(s.revoke(), None);
    assert_eq!(
        s.begin(request(4)).unwrap(),
        Start::Stock { superseded: None }
    );
}

#[test]
fn tokens_cannot_cross_controller_lifetimes() {
    let mut a = ChooserSession::new(policy(), 1, 2, true).unwrap();
    let mut b = ChooserSession::new(policy(), 1, 2, true).unwrap();
    let old = opened(a.begin(request(1)).unwrap());
    let new = opened(b.begin(request(1)).unwrap());
    assert_ne!(old, new);
    assert!(b
        .complete(old, request(1).scope, Choice::ClipboardImage)
        .is_err());
    assert_eq!(
        b.complete(new, request(1).scope, Choice::ClipboardImage)
            .unwrap(),
        Decision::ClipboardImage
    );
}
