#[path = "support/interaction.rs"]
mod interaction;

use bms_sdk::{
    actions::{BrowserAction, InputContext, WheelDirection},
    gestures::{GestureInput, MouseButton},
    project::ProjectKind,
};
use interaction::Example;
use serde_json::json;

const EXAMPLE: Example = Example {
    folder: "mouse-gestures",
    kind: ProjectKind::Gestures,
};
const PUBLIC: InputContext = InputContext {
    private: false,
    user_gesture: true,
    used_by_page: false,
};

fn stroke(points: &[(i32, i32)]) -> Option<BrowserAction> {
    let input = GestureInput::Stroke {
        points: points.to_vec(),
    };
    EXAMPLE
        .package()
        .gestures()
        .unwrap()
        .resolve(PUBLIC, &input)
}

#[test]
fn policy_rejects_ambiguous_unbounded_or_executable_gestures() {
    assert!(EXAMPLE.accepts(&EXAMPLE.policy()));
    EXAMPLE.assert_rejects(&[
        ("/schemaVersion", json!(2)),
        ("/minStrokePx", json!(9)),
        ("/minStrokePx", json!(101)),
        ("/strokes", json!([])),
        ("/strokes", json!(null)),
        ("/strokes/0/path", json!([])),
        ("/strokes/0/path", json!(["left", "left"])),
        ("/strokes/0/path", json!(["up", "down", "up", "down", "up"])),
        ("/strokes/0/path", json!(["right"])),
        ("/strokes/0/path", json!(["diagonal"])),
        ("/strokes/0/action", json!("openUrl")),
        ("/strokes/0/url", json!("https://example.com")),
        ("/rocker", json!(null)),
        ("/rocker", json!({"leftThenRight": "goBack"})),
        ("/wheel/up", json!("runScript")),
        ("/script", json!("anything")),
    ]);
    let too_many: Vec<_> = (0..17)
        .map(|_| json!({"path": ["up"], "action": "newTab"}))
        .collect();
    EXAMPLE.assert_rejects(&[("/strokes", json!(too_many))]);
    assert!(!EXAMPLE.accepts(&json!({"schemaVersion": 1, "minStrokePx": 30})));
    let wheel_only = json!({"schemaVersion": 1, "minStrokePx": 30,
        "wheel": {"up": "previousTab", "down": "nextTab"}});
    assert!(EXAMPLE.accepts(&wheel_only));
}

#[test]
fn strokes_match_whole_paths_and_ignore_unclear_movement() {
    assert_eq!(stroke(&[(0, 0), (-30, 0)]), Some(BrowserAction::GoBack));
    assert_eq!(stroke(&[(0, 0), (90, 20)]), Some(BrowserAction::GoForward));
    let slow_corner: Vec<_> = (0..=20)
        .map(|step| (0, step * 5))
        .chain((1..=20).map(|step| (step * 5, 100)))
        .collect();
    assert_eq!(stroke(&slow_corner), Some(BrowserAction::CloseTab));

    for unmatched in [
        vec![],
        vec![(0, 0)],
        vec![(0, 0), (-29, 0)],
        vec![(0, 0), (-50, 50)],
        vec![(0, 0), (0, 60)],
        vec![(0, 0), (-60, 0), (0, 0)],
        vec![(0, 0), (60, 0), (60, 60), (0, 60), (0, 0), (60, 0)],
        vec![(0, 0); 513],
    ] {
        assert_eq!(stroke(&unmatched), None, "{} points", unmatched.len());
    }
    // Extreme coordinates can't overflow the comparison.
    assert_eq!(
        stroke(&[(i32::MAX, 0), (i32::MIN, 0)]),
        Some(BrowserAction::GoBack)
    );
}

#[test]
fn rocker_and_wheel_run_only_when_declared() {
    let package = EXAMPLE.package();
    let policy = package.gestures().unwrap();
    let held = |held| GestureInput::Rocker { held };
    let wheel = |direction| GestureInput::Wheel { direction };
    for (input, action) in [
        (held(MouseButton::Left), BrowserAction::GoForward),
        (held(MouseButton::Right), BrowserAction::GoBack),
        (wheel(WheelDirection::Up), BrowserAction::PreviousTab),
        (wheel(WheelDirection::Down), BrowserAction::NextTab),
    ] {
        assert_eq!(policy.resolve(PUBLIC, &input), Some(action));
        let mut strokes_only = policy.clone();
        strokes_only.rocker = None;
        strokes_only.wheel = None;
        assert_eq!(strokes_only.resolve(PUBLIC, &input), None);
    }
}

#[test]
fn private_windows_synthetic_input_and_busy_pages_keep_native_behavior() {
    let package = EXAMPLE.package();
    let input = GestureInput::Rocker {
        held: MouseButton::Right,
    };
    for context in [
        InputContext {
            private: true,
            ..PUBLIC
        },
        InputContext {
            user_gesture: false,
            ..PUBLIC
        },
        InputContext {
            used_by_page: true,
            ..PUBLIC
        },
    ] {
        assert_eq!(package.gestures().unwrap().resolve(context, &input), None);
    }
}

#[test]
fn fixture_checks_every_declared_result() {
    EXAMPLE.assert_fixture_is_strict("action");
}
