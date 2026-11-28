use bms_sdk::{
    commands::{Activation, CommandAction, CommandButton, CommandSession, Placement},
    replay_fixture,
    sidebar::{Side, SidebarOpen, SidebarSession},
    validate_sidebar, MockHost, ValidatedMod, STOCK_LAYOUT,
};
use serde_json::{json, Value};

const MANIFEST: &[u8] = include_bytes!("../../../examples/reading-sidebar/manifest.json");
const POLICY: &[u8] = include_bytes!("../../../examples/reading-sidebar/sidebar.json");
const FIXTURE: &[u8] = include_bytes!("../../../examples/fixtures/reading-sidebar.json");

fn package() -> ValidatedMod {
    validate_sidebar(MANIFEST, POLICY).unwrap()
}

fn request() -> SidebarOpen {
    SidebarOpen {
        window: 11,
        target_generation: 1,
        private: false,
        granted: true,
        user_gesture: true,
        slot_available: true,
    }
}

fn click(session: &SidebarSession, event_id: u64) -> Activation {
    Activation {
        session: session.token(),
        window: 11,
        target_generation: 1,
        event_id,
        button: CommandButton {
            action: CommandAction::ZoomIn,
            placement: Placement::Sidebar,
        },
        private: false,
        user_gesture: true,
        native_enabled: true,
    }
}

#[test]
fn sidebar_policy_checks_structure_bounds_and_literal_text() {
    let package = package();
    let policy = package.sidebar().unwrap();
    assert_eq!(policy.side, Side::Right);
    assert_eq!(policy.width_px, 320);
    assert_eq!(policy.blocks.len(), 6);
    assert_eq!(package.layout(), STOCK_LAYOUT);
    assert!(!package.has_tab_layout());
    assert!(package.commands().is_none());
    assert!(package.theme().is_none());
    let original: Value = serde_json::from_slice(POLICY).unwrap();
    for (key, value) in [
        ("schemaVersion", json!(2)),
        ("widthPx", json!(219)),
        ("widthPx", json!(481)),
        ("widthPx", json!(320.5)),
        ("side", json!("overlay")),
        ("blocks", json!([])),
        ("blocks", json!(vec![json!({"type":"text","text":"x"}); 13])),
        (
            "blocks",
            json!([{"type":"webview","url":"https://example.com"}]),
        ),
        ("blocks", json!([{"type":"input","text":"Password"}])),
        ("blocks", json!([{"type":"action","action":"openUrl"}])),
        (
            "blocks",
            json!([{"type":"action","action":"zoomIn","label":"Confirm"}]),
        ),
        (
            "blocks",
            json!([{"type":"action","action":"zoomIn"},{"type":"action","action":"zoomIn"}]),
        ),
        ("blocks", json!([{"type":"heading","text":"x".repeat(81)}])),
        (
            "blocks",
            json!([{"type":"text","text":"\u{00e9}".repeat(129)}]),
        ),
        (
            "blocks",
            json!(vec![json!({"type":"text","text":"x".repeat(256)}); 5]),
        ),
        ("blocks", json!([{"type":"text","text":"<script>"}])),
        ("blocks", json!([{"type":"text","text":"x\n y"}])),
        ("blocks", json!([{"type":"text","text":"a\u{202e}b"}])),
        ("blocks", json!([{"type":"text","text":"a\u{200b}b"}])),
        ("blocks", json!([{"type":"text","text":" trailing "} ])),
        ("allowPrivate", json!(true)),
        ("openOnEnable", json!(true)),
    ] {
        let mut bad = original.clone();
        bad[key] = value;
        assert!(
            validate_sidebar(MANIFEST, bad.to_string().as_bytes()).is_err(),
            "{key}"
        );
    }
    for width in [220, 480] {
        let valid = json!({"schemaVersion":1,"side":"left","widthPx":width,"blocks":[{"type":"text","text":"R\u{00e9}sum\u{00e9}"}]});
        assert!(validate_sidebar(MANIFEST, valid.to_string().as_bytes()).is_ok());
    }
    let duplicate = br#"{"schemaVersion":1,"side":"left","side":"right","widthPx":320,"blocks":[{"type":"text","text":"OK"}]}"#;
    assert!(validate_sidebar(MANIFEST, duplicate).is_err());
}

#[test]
fn open_requires_consent_gesture_available_slot_and_public_scope() {
    let package = package();
    for bad in [
        SidebarOpen {
            window: 0,
            ..request()
        },
        SidebarOpen {
            target_generation: 0,
            ..request()
        },
        SidebarOpen {
            private: true,
            ..request()
        },
        SidebarOpen {
            granted: false,
            ..request()
        },
        SidebarOpen {
            user_gesture: false,
            ..request()
        },
        SidebarOpen {
            slot_available: false,
            ..request()
        },
    ] {
        assert!(SidebarSession::open(&package, bad).is_err());
    }
    assert!(CommandSession::new(&package, 11, 1, false, true).is_err());
    let panel = SidebarSession::open(&package, request()).unwrap();
    assert_eq!(panel.visible_policy(false), package.sidebar());
    assert!(panel.visible_policy(true).is_none());
}

#[test]
fn activation_is_scoped_to_declared_button_lifetime_and_target() {
    let package = package();
    let mut panel = SidebarSession::open(&package, request()).unwrap();
    let first = click(&panel, 1);
    assert!(panel
        .activate(Activation {
            window: 12,
            ..first
        })
        .is_err());
    assert_eq!(panel.activate(first).unwrap(), CommandAction::ZoomIn);
    assert!(panel.activate(first).is_err());
    for (id, bad) in [
        (
            2,
            Activation {
                private: true,
                ..first
            },
        ),
        (
            3,
            Activation {
                user_gesture: false,
                ..first
            },
        ),
        (
            4,
            Activation {
                native_enabled: false,
                ..first
            },
        ),
        (
            5,
            Activation {
                button: CommandButton {
                    action: CommandAction::ZoomIn,
                    placement: Placement::Toolbar,
                },
                ..first
            },
        ),
        (
            6,
            Activation {
                button: CommandButton {
                    action: CommandAction::ToggleBookmarkBar,
                    placement: Placement::Sidebar,
                },
                ..first
            },
        ),
    ] {
        assert!(panel
            .activate(Activation {
                event_id: id,
                ..bad
            })
            .is_err());
        assert!(panel.activate(click(&panel, id)).is_err());
    }
    panel.advance_target(2).unwrap();
    assert!(panel.advance_target(1).is_err());
    assert!(panel.activate(click(&panel, 7)).is_err());
    let fresh = Activation {
        target_generation: 2,
        ..click(&panel, 7)
    };
    assert_eq!(panel.activate(fresh).unwrap(), CommandAction::ZoomIn);
    panel.close();
    assert!(panel.visible_policy(false).is_none());
    assert!(panel.advance_target(3).is_err());
    assert!(panel
        .activate(Activation {
            event_id: 8,
            ..fresh
        })
        .is_err());
}

#[test]
fn repeated_open_close_has_unique_lifetimes_and_no_stale_activation() {
    let package = package();
    let mut previous = None;
    for _ in 0..1000 {
        let mut panel = SidebarSession::open(&package, request()).unwrap();
        if let Some(event) = previous {
            assert!(panel.activate(event).is_err());
        }
        let event = click(&panel, 1);
        assert_eq!(panel.activate(event).unwrap(), CommandAction::ZoomIn);
        assert!(panel.activate(event).is_err());
        panel.close();
        assert!(panel.visible_policy(false).is_none());
        assert!(panel.activate(click(&panel, 2)).is_err());
        previous = Some(event);
    }
}

#[test]
fn mock_enable_never_opens_panel_and_disable_closes_it() {
    let package = package();
    let mut host = MockHost::default();
    assert!(host.open_sidebar(request()).is_err());
    host.enable(package.clone()).unwrap();
    assert_eq!(host.sidebar(), package.sidebar());
    assert!(host.visible_sidebar(false).is_none());
    assert!(host.close_sidebar().is_err());
    assert!(host
        .open_sidebar(SidebarOpen {
            private: true,
            ..request()
        })
        .is_err());
    host.open_sidebar(request()).unwrap();
    assert!(host.open_sidebar(request()).is_err());
    assert_eq!(host.visible_sidebar(false), package.sidebar());
    assert!(host.visible_sidebar(true).is_none());
    host.close_sidebar().unwrap();
    assert!(host.visible_sidebar(false).is_none());
    host.open_sidebar(request()).unwrap();
    host.disable(package.id()).unwrap();
    assert!(host.is_stock());
    assert!(host.visible_sidebar(false).is_none());
    assert_eq!(replay_fixture(&package, FIXTURE).unwrap(), 11);
    let mut bad: Value = serde_json::from_slice(FIXTURE).unwrap();
    bad["steps"][3] = json!({"op":"assertSidebarStock","private":false});
    assert!(replay_fixture(&package, bad.to_string().as_bytes()).is_err());
}
