use bms_sdk::commands::{Activation, CommandAction, CommandButton, CommandSession, Placement};
use bms_sdk::{replay_fixture, validate_commands, MockHost, ValidatedMod, STOCK_LAYOUT};
use serde_json::{json, Value};

const MANIFEST: &[u8] = include_bytes!("../../../examples/chrome-commands/manifest.json");
const POLICY: &[u8] = include_bytes!("../../../examples/chrome-commands/commands.json");
const SCENARIO: &[u8] = include_bytes!("../../../examples/fixtures/chrome-commands.json");

fn package() -> ValidatedMod {
    validate_commands(MANIFEST, POLICY).unwrap()
}

fn button(action: CommandAction, placement: Placement) -> CommandButton {
    CommandButton { action, placement }
}

fn event(session: &CommandSession, id: u64) -> Activation {
    Activation {
        session: session.token(),
        window: 11,
        target_generation: 1,
        event_id: id,
        button: button(CommandAction::ZoomIn, Placement::Toolbar),
        private: false,
        user_gesture: true,
        native_enabled: true,
    }
}

#[test]
fn command_policy_is_bounded_and_typed() {
    let package = package();
    assert_eq!(package.commands().unwrap().buttons.len(), 4);
    assert_eq!(package.layout(), STOCK_LAYOUT);
    assert!(!package.has_tab_layout());
    assert!(package.theme().is_none());
    let original: Value = serde_json::from_slice(POLICY).unwrap();
    for (key, value) in [
        ("schemaVersion", json!(0)),
        ("buttons", json!([])),
        (
            "buttons",
            json!([{"action":"zoomIn","placement":"sidebar"}]),
        ),
        (
            "buttons",
            json!([{"action":"openUrl","placement":"toolbar"}]),
        ),
        (
            "buttons",
            json!([{"action":"openFind","placement":"pageContextMenu"}]),
        ),
        (
            "buttons",
            json!([{"action":"openFind","placement":"toolbar","label":"Secure"}]),
        ),
        (
            "buttons",
            json!([{"action":"openFind","placement":"toolbar","handler":"script"}]),
        ),
        (
            "buttons",
            json!([original["buttons"][0], original["buttons"][0]]),
        ),
        ("buttons", json!(vec![original["buttons"][0].clone(); 9])),
        ("allowPrivate", json!(true)),
    ] {
        let mut bad = original.clone();
        bad[key] = value;
        assert!(
            validate_commands(MANIFEST, bad.to_string().as_bytes()).is_err(),
            "{key}"
        );
    }
    let duplicate = br#"{"schemaVersion":1,"buttons":[{"action":"zoomIn","action":"zoomOut","placement":"toolbar"}]}"#;
    assert!(validate_commands(MANIFEST, duplicate).is_err());
    let same_action_distinct_placement = json!({"schemaVersion":1,"buttons":[
        {"action":"zoomIn","placement":"toolbar"},{"action":"zoomIn","placement":"chromeContextMenu"}
    ]});
    assert!(validate_commands(
        MANIFEST,
        same_action_distinct_placement.to_string().as_bytes()
    )
    .is_ok());
    let mut mock = MockHost::default();
    mock.enable(package.clone()).unwrap();
    assert_eq!(mock.commands(), package.commands());
    mock.disable(package.id()).unwrap();
    assert!(mock.is_stock());
    assert_eq!(replay_fixture(&package, SCENARIO).unwrap(), 5);
}

#[test]
fn grants_scope_gesture_and_native_enablement_are_required() {
    let package = package();
    for (window, generation, private, granted) in [
        (0, 1, false, true),
        (11, 0, false, true),
        (11, 1, true, true),
        (11, 1, false, false),
    ] {
        assert!(CommandSession::new(&package, window, generation, private, granted).is_err());
    }
    let mut session = CommandSession::new(&package, 11, 1, false, true).unwrap();
    let mut wrong = event(&session, 1);
    wrong.window = 12;
    assert!(session.activate(wrong).is_err());
    let click = event(&session, 1);
    assert_eq!(session.activate(click).unwrap(), CommandAction::ZoomIn);
    assert!(session.activate(click).is_err());
    for (id, private, gesture, enabled) in [
        (2, true, true, true),
        (3, false, false, true),
        (4, false, true, false),
    ] {
        let mut denied = event(&session, id);
        denied.private = private;
        denied.user_gesture = gesture;
        denied.native_enabled = enabled;
        assert!(session.activate(denied).is_err());
        assert!(session.activate(event(&session, id)).is_err());
    }
    let mut denied = event(&session, 5);
    denied.button = button(CommandAction::ZoomIn, Placement::ChromeContextMenu);
    assert!(session.activate(denied).is_err());
    let mut allowed = event(&session, 6);
    allowed.button = button(CommandAction::OpenFind, Placement::ChromeContextMenu);
    assert_eq!(session.activate(allowed).unwrap(), CommandAction::OpenFind);
}

#[test]
fn lifetime_and_target_generation_refuse_stale_callbacks() {
    let package = package();
    let mut old = CommandSession::new(&package, 11, 1, false, true).unwrap();
    let stale = event(&old, 1);
    let mut new = CommandSession::new(&package, 11, 1, false, true).unwrap();
    assert_ne!(old.token(), new.token());
    assert!(new.activate(stale).is_err());
    old.revoke();
    assert!(old.activate(stale).is_err());
    assert!(old.advance_target(2).is_err());
    for id in 1..=1000 {
        let click = event(&new, id);
        assert_eq!(new.activate(click).unwrap(), CommandAction::ZoomIn);
        assert!(new.activate(click).is_err());
    }
    new.advance_target(2).unwrap();
    assert!(new.advance_target(1).is_err());
    assert!(new.activate(event(&new, 1001)).is_err());
    let mut fresh = event(&new, 1001);
    fresh.target_generation = 2;
    assert_eq!(new.activate(fresh).unwrap(), CommandAction::ZoomIn);
    new.revoke();
    assert!(new
        .activate(Activation {
            event_id: 1002,
            ..fresh
        })
        .is_err());
}
