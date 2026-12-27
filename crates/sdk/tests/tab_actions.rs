#[path = "support/interaction.rs"]
mod interaction;

use bms_sdk::{
    actions::{BrowserAction, InputContext, WheelDirection},
    project::ProjectKind,
    tab_actions::{TabActionPolicy, TabDecision, TabInput},
};
use interaction::Example;
use serde_json::json;

const EXAMPLE: Example = Example {
    folder: "tab-mouse-actions",
    kind: ProjectKind::TabActions,
};
const PUBLIC: InputContext = InputContext {
    private: false,
    user_gesture: true,
    used_by_page: false,
};

fn policy() -> TabActionPolicy {
    *EXAMPLE.package().tab_actions().unwrap()
}

fn scroll(policy: &TabActionPolicy, direction: WheelDirection, active: u16) -> Option<u16> {
    let input = TabInput::Wheel {
        direction,
        since_last_switch_ms: 500,
        active,
        count: 3,
        strip_scrolls: false,
    };
    match policy.decide(PUBLIC, input)? {
        TabDecision::Activate { index } => Some(index),
        TabDecision::Run { .. } => panic!("scrolling only switches tabs"),
    }
}

#[test]
fn policy_rejects_unsafe_or_unbounded_actions() {
    assert!(EXAMPLE.accepts(&EXAMPLE.policy()));
    EXAMPLE.assert_rejects(&[
        ("/schemaVersion", json!(2)),
        ("/doubleClick", json!(null)),
        ("/doubleClick/action", json!("goBack")),
        ("/doubleClick/action", json!("newTab")),
        ("/doubleClick/includePinned", json!("yes")),
        ("/doubleClick/confirm", json!(true)),
        ("/wheel", json!(null)),
        ("/wheel/minIntervalMs", json!(501)),
        ("/wheel/minIntervalMs", json!(-1)),
        ("/wheel/speed", json!(2)),
        ("/middleClick", json!("closeTab")),
    ]);
    assert!(!EXAMPLE.accepts(&json!({"schemaVersion": 1})));
}

#[test]
fn double_click_spares_pinned_tabs_and_tab_buttons() {
    let click = |pinned, on_button| TabInput::DoubleClick { pinned, on_button };
    let close = Some(TabDecision::Run {
        action: BrowserAction::CloseTab,
    });
    let mut policy = policy();
    assert_eq!(policy.decide(PUBLIC, click(false, false)), close);
    assert_eq!(policy.decide(PUBLIC, click(true, false)), None);
    assert_eq!(policy.decide(PUBLIC, click(false, true)), None);
    policy.double_click.as_mut().unwrap().include_pinned = true;
    assert_eq!(policy.decide(PUBLIC, click(true, false)), close);
    assert_eq!(policy.decide(PUBLIC, click(true, true)), None);
    policy.double_click = None;
    assert_eq!(policy.decide(PUBLIC, click(false, false)), None);
}

#[test]
fn scrolling_stops_at_the_ends_unless_it_wraps() {
    use WheelDirection::{Down, Up};
    let mut policy = policy();
    assert_eq!(scroll(&policy, Down, 0), Some(1));
    assert_eq!(scroll(&policy, Down, 2), None);
    assert_eq!(scroll(&policy, Up, 1), Some(0));
    assert_eq!(scroll(&policy, Up, 0), None);
    policy.wheel.as_mut().unwrap().wrap = true;
    assert_eq!(scroll(&policy, Down, 2), Some(0));
    assert_eq!(scroll(&policy, Up, 0), Some(2));
    policy.wheel.as_mut().unwrap().reverse = true;
    assert_eq!(scroll(&policy, Down, 0), Some(2));
    assert_eq!(scroll(&policy, Up, 0), Some(1));
}

#[test]
fn scrolling_yields_to_the_strip_the_interval_and_invalid_models() {
    let policy = policy();
    let wheel = |since_last_switch_ms, active, count, strip_scrolls| {
        policy.decide(
            PUBLIC,
            TabInput::Wheel {
                direction: WheelDirection::Down,
                since_last_switch_ms,
                active,
                count,
                strip_scrolls,
            },
        )
    };
    assert_eq!(
        wheel(80, 0, 512, false),
        Some(TabDecision::Activate { index: 1 })
    );
    assert_eq!(wheel(79, 0, 512, false), None);
    assert_eq!(wheel(80, 0, 512, true), None);
    for (active, count) in [(0, 0), (0, 1), (3, 3), (0, 513), (u16::MAX, u16::MAX)] {
        assert_eq!(wheel(80, active, count, false), None, "{active}/{count}");
    }
}

#[test]
fn ineligible_input_keeps_the_native_tab_strip() {
    let input = TabInput::DoubleClick {
        pinned: false,
        on_button: false,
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
    ] {
        assert_eq!(policy().decide(context, input), None);
    }
}

#[test]
fn fixture_checks_every_declared_result() {
    EXAMPLE.assert_fixture_is_strict("decision");
}
