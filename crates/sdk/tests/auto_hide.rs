#[path = "support/interaction.rs"]
mod interaction;

use bms_sdk::{
    auto_hide::{AutoHideObservation, AutoHideSession, VisibilityHold, ORIGIN_NOTICE_MS},
    project::ProjectKind,
    MockHost,
};
use interaction::Example;
use serde_json::json;

const EXAMPLE: Example = Example {
    folder: "bar-auto-hide",
    kind: ProjectKind::AutoHide,
};
const BARS_PX: u16 = 76;

fn at(at_ms: u64, pointer_px: Option<u16>) -> AutoHideObservation {
    AutoHideObservation {
        at_ms,
        pointer_px,
        region_height_px: BARS_PX,
        origin_changed: false,
        holds: Vec::new(),
    }
}

/// Bars hidden at 600 ms, with the pointer in the page.
fn hidden() -> AutoHideSession {
    let mut session = AutoHideSession::new(EXAMPLE.package().auto_hide().unwrap());
    assert!(session.visible());
    assert!(session.observe(&at(0, Some(400))).unwrap());
    assert!(session.observe(&at(599, Some(400))).unwrap());
    assert!(!session.observe(&at(600, Some(400))).unwrap());
    session
}

#[test]
fn policy_rejects_unknown_regions_and_extreme_timing() {
    assert!(EXAMPLE.accepts(&EXAMPLE.policy()));
    EXAMPLE.assert_rejects(&[
        ("/schemaVersion", json!(2)),
        ("/regions", json!([])),
        ("/regions", json!(["toolbar", "toolbar"])),
        ("/regions", json!(["tabStrip"])),
        ("/regions", json!(["securityWarning"])),
        ("/revealZonePx", json!(0)),
        ("/revealZonePx", json!(17)),
        ("/revealDelayMs", json!(1001)),
        ("/hideDelayMs", json!(199)),
        ("/hideDelayMs", json!(5001)),
        ("/ignoreHolds", json!(true)),
        ("/originNoticeMs", json!(0)),
    ]);
}

#[test]
fn pointer_reveals_at_the_edge_and_keeps_bars_while_over_them() {
    let mut session = hidden();
    assert!(!session.observe(&at(700, Some(4))).unwrap());
    assert!(!session.observe(&at(900, Some(4))).unwrap());
    assert!(!session.observe(&at(1000, Some(3))).unwrap());
    // Leaving the edge early cancels the reveal.
    assert!(!session.observe(&at(1050, Some(200))).unwrap());
    assert!(!session.observe(&at(1100, Some(3))).unwrap());
    assert!(session.observe(&at(1200, Some(3))).unwrap());
    assert!(session.observe(&at(9000, Some(BARS_PX - 1))).unwrap());
    assert!(session.observe(&at(9100, None)).unwrap());
    // Returning to the bars cancels the hide.
    assert!(session.observe(&at(9600, Some(10))).unwrap());
    assert!(session.observe(&at(9700, None)).unwrap());
    assert!(session.observe(&at(10_299, None)).unwrap());
    assert!(!session.observe(&at(10_300, None)).unwrap());
}

#[test]
fn a_new_origin_always_shows_the_bars_for_the_full_notice() {
    let mut session = hidden();
    let mut navigation = at(1000, Some(400));
    navigation.origin_changed = true;
    assert!(session.observe(&navigation).unwrap());
    let end = 1000 + ORIGIN_NOTICE_MS;
    assert!(session.observe(&at(end - 1, Some(400))).unwrap());
    assert!(session.observe(&at(end, Some(400))).unwrap());
    assert!(!session.observe(&at(end + 600, Some(400))).unwrap());
}

#[test]
fn every_hold_shows_the_bars_at_once() {
    for hold in [
        VisibilityHold::KeyboardFocus,
        VisibilityHold::OpenMenu,
        VisibilityHold::PermissionPrompt,
        VisibilityHold::SecurityWarning,
        VisibilityHold::TabDrag,
        VisibilityHold::Accessibility,
    ] {
        let mut session = hidden();
        let mut held = at(601, Some(400));
        held.holds = vec![hold];
        assert!(session.observe(&held).unwrap(), "{hold:?}");
        held.at_ms = 60_000;
        assert!(session.observe(&held).unwrap(), "{hold:?}");
        assert!(session.observe(&at(60_001, Some(400))).unwrap());
        assert!(!session.observe(&at(60_601, Some(400))).unwrap());
    }
}

#[test]
fn stale_observations_fail_visible() {
    let mut session = hidden();
    assert!(session.observe(&at(599, Some(400))).is_err());
    assert!(session.visible());
}

#[test]
fn mock_restarts_visible_and_drops_state_on_disable() {
    let package = EXAMPLE.package();
    let mut mock = MockHost::default();
    assert!(mock.observe_auto_hide(&at(0, None)).is_err());
    for _ in 0..2 {
        mock.enable(package.clone()).unwrap();
        assert!(mock.observe_auto_hide(&at(0, None)).unwrap());
        assert!(!mock.observe_auto_hide(&at(600, None)).unwrap());
        mock.disable(package.id()).unwrap();
        assert!(mock.is_stock());
        assert!(mock.observe_auto_hide(&at(700, None)).is_err());
    }
}

#[test]
fn fixture_checks_every_declared_result() {
    EXAMPLE.assert_fixture_is_strict("visible");
}
