use bms_sdk::{
    tab_groups::{
        DragFeedback, DragHit, DragSample, DropEdge, DropTarget, Group, GroupAction, GroupDrag,
        GroupDrop, GroupIntent, Tab, TabGroupModel, TabGroupPolicy,
    },
    validate,
};
use serde_json::{json, Value};
use std::num::NonZeroU32;

fn id(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap()
}

fn manifest(declare: bool) -> Value {
    let mut capabilities = vec!["ui.layout.tabs", "ui.layout.rows"];
    if declare {
        capabilities.push("ui.tab-groups");
    }
    json!({
        "schemaVersion": 1, "id": "org.example.tab-groups", "name": "Tab groups",
        "version": "0.1.0", "sdk": ">=0.1.0 <0.2.0",
        "entry": {"kind": "declarative", "path": "layout.json"},
        "capabilities": capabilities, "slots": [{"id": "tab-strip", "mode": "exclusive"}],
        "license": "MIT"
    })
}

fn layout() -> Value {
    json!({
        "tabHeightPx": 40, "tabGapPx": 4,
        "rowPolicy": {"version": 1, "rules": [{"group": "activeGroup", "minMembers": 2, "row": 1}]},
        "tabGroupPolicy": {
            "version": 1, "collapseInactive": true, "restoreLastActive": true, "ungroup": true,
            "drag": {
                "dwellMs": 250, "reorderMembers": true, "unstackToPrimary": true,
                "dissolveUnnamedSingleton": true
            },
            "appearance": {"memberCount": true, "representative": true}
        }
    })
}

fn policy() -> TabGroupPolicy {
    let package = validate(
        manifest(true).to_string().as_bytes(),
        layout().to_string().as_bytes(),
        None,
    )
    .unwrap();
    assert!(package.row_policy().is_some());
    package.tab_group_policy().unwrap().clone()
}

fn model(active: u32) -> TabGroupModel {
    TabGroupModel {
        revision: 17,
        tabs: [
            (1, None),
            (2, None),
            (3, Some(10)),
            (4, Some(10)),
            (5, Some(20)),
        ]
        .into_iter()
        .map(|(tab, group)| Tab {
            id: id(tab),
            group: group.map(id),
            pinned: false,
            split: false,
        })
        .collect(),
        groups: vec![
            Group {
                id: id(10),
                collapsed: false,
                named: false,
                saved: false,
            },
            Group {
                id: id(20),
                collapsed: true,
                named: true,
                saved: true,
            },
        ],
        active: id(active),
        single_selection: true,
        editable: true,
    }
}

fn sample(source: u32, hit: DragHit, at_ms: u64) -> DragSample {
    DragSample {
        source: id(source),
        hit,
        at_ms,
    }
}

fn apply(revision: u64, action: GroupAction) -> GroupDrop {
    GroupDrop::Apply(GroupIntent { revision, action })
}

#[test]
fn declaration_is_required_on_both_sides_and_bounds_are_enforced() {
    let check = |declared: bool, value: Value| {
        validate(
            manifest(declared).to_string().as_bytes(),
            value.to_string().as_bytes(),
            None,
        )
    };
    assert!(check(true, layout()).is_ok());
    assert!(check(false, layout()).is_err());

    let mut no_policy = layout();
    no_policy.as_object_mut().unwrap().remove("tabGroupPolicy");
    assert!(check(false, no_policy.clone()).is_ok());
    assert!(check(true, no_policy).is_err());

    for invalid in [
        json!(null),
        json!({"version":1}),
        json!({"version":2,"ungroup":true}),
        json!({"version":1,"drag":{"dwellMs":99}}),
        json!({"version":1,"drag":{"dwellMs":1001}}),
        json!({"version":1,"drag":{"dwellMs":250,"dissolveUnnamedSingleton":true}}),
        json!({"version":1,"appearance":{"memberCount":true,"text":"custom"}}),
    ] {
        let mut payload = layout();
        payload["tabGroupPolicy"] = invalid;
        assert!(check(true, payload).is_err());
    }
}

#[test]
fn a_center_dwell_creates_or_extends_a_group_but_a_quick_drop_does_not() {
    let policy = policy();
    let mut strip = model(1);
    let center = DragHit::PrimaryCenter(DropTarget::Tab(id(2)));
    let mut drag = GroupDrag::default();
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 300)),
        GroupDrop::Stock
    );
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 100)),
        DragFeedback::Pending
    );
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 349)),
        GroupDrop::Stock
    );
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 400)),
        DragFeedback::Pending
    );
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 650)),
        DragFeedback::Armed
    );
    strip.revision = 18;
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 650)),
        apply(
            18,
            GroupAction::Create {
                source: id(1),
                target: id(2)
            }
        )
    );
    let header = DragHit::PrimaryCenter(DropTarget::Group(id(20)));
    drag.observe(&policy, &strip, sample(1, header, 700));
    assert_eq!(
        drag.release(&policy, &strip, sample(1, header, 950)),
        apply(
            18,
            GroupAction::MoveTo {
                source: id(1),
                group: id(20),
                dissolve_previous: false
            }
        )
    );
}

#[test]
fn a_disappearing_target_changed_hit_or_cancelled_capture_cannot_reuse_dwell() {
    let policy = policy();
    let mut strip = model(1);
    let center = DragHit::PrimaryCenter(DropTarget::Tab(id(2)));
    let header = DragHit::PrimaryCenter(DropTarget::Group(id(20)));
    let mut drag = GroupDrag::default();
    drag.observe(&policy, &strip, sample(1, center, 100));
    assert_eq!(
        drag.release(&policy, &strip, sample(1, header, 500)),
        GroupDrop::Stock
    );
    drag.observe(&policy, &strip, sample(1, center, 550));
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 510)),
        GroupDrop::Stock
    );
    drag.observe(&policy, &strip, sample(1, center, 600));
    drag.cancel();
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 900)),
        GroupDrop::Stock
    );
    drag.observe(&policy, &strip, sample(1, center, 1000));
    strip.tabs.remove(1);
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 1300)),
        GroupDrop::Stock
    );
}

#[test]
fn member_drag_can_reorder_transfer_or_unstack_with_singleton_protection() {
    let policy = policy();
    let mut strip = model(3);
    let member = DragHit::MemberEdge(id(4), DropEdge::After);
    let header = DragHit::PrimaryCenter(DropTarget::Group(id(20)));
    let anchor = DropTarget::Tab(id(2));
    let primary = DragHit::PrimaryEdge(anchor, DropEdge::Before);
    let mut drag = GroupDrag::default();
    assert_eq!(
        drag.release(&policy, &strip, sample(3, member, 100)),
        apply(
            17,
            GroupAction::Reorder {
                source: id(3),
                target: id(4),
                edge: DropEdge::After
            }
        )
    );
    assert_eq!(
        drag.release(&policy, &strip, sample(3, header, 200)),
        GroupDrop::KeepGroup
    );
    drag.observe(&policy, &strip, sample(3, header, 300));
    assert_eq!(
        drag.release(&policy, &strip, sample(3, header, 550)),
        apply(
            17,
            GroupAction::MoveTo {
                source: id(3),
                group: id(20),
                dissolve_previous: true
            }
        )
    );
    assert_eq!(
        drag.release(&policy, &strip, sample(3, primary, 600)),
        apply(
            17,
            GroupAction::Remove {
                source: id(3),
                anchor,
                edge: DropEdge::Before,
                dissolve_previous: true
            }
        )
    );
    for (named, saved) in [(true, false), (false, true)] {
        strip.groups[0].named = named;
        strip.groups[0].saved = saved;
        assert_eq!(
            drag.release(&policy, &strip, sample(3, primary, 700)),
            apply(
                17,
                GroupAction::Remove {
                    source: id(3),
                    anchor,
                    edge: DropEdge::Before,
                    dissolve_previous: false
                }
            )
        );
    }
}

#[test]
fn ineligible_gestures_keep_native_behavior() {
    let policy = policy();
    let strip = model(1);
    let anchor = DropTarget::Tab(id(2));
    let mut drag = GroupDrag::default();
    assert_eq!(
        drag.release(
            &policy,
            &strip,
            sample(1, DragHit::PrimaryEdge(anchor, DropEdge::Before), 0)
        ),
        GroupDrop::Stock
    );
    let center = DragHit::PrimaryCenter(anchor);
    let mut strip = strip;
    strip.revision = 0;
    assert_eq!(
        drag.release(&policy, &strip, sample(1, center, 300)),
        GroupDrop::Stock
    );
    strip.revision = 17;
    strip.tabs[0].pinned = true;
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 300)),
        DragFeedback::Stock
    );
    strip.tabs[0].pinned = false;
    strip.tabs[1].split = true;
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 300)),
        DragFeedback::Stock
    );
    strip.tabs[1].split = false;
    strip.single_selection = false;
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 300)),
        DragFeedback::Stock
    );
    strip.single_selection = true;
    strip.editable = false;
    assert_eq!(
        drag.observe(&policy, &strip, sample(1, center, 300)),
        DragFeedback::Stock
    );
}

#[test]
fn group_switching_collapse_activation_and_appearance_use_fresh_native_members() {
    let policy = policy();
    let mut strip = model(5);
    assert_eq!(
        policy.next_collapse(&strip).unwrap().action,
        GroupAction::SetCollapsed {
            group: id(20),
            collapsed: false
        }
    );
    strip.groups[1].collapsed = false;
    assert_eq!(
        policy.next_collapse(&strip).unwrap().action,
        GroupAction::SetCollapsed {
            group: id(10),
            collapsed: true
        }
    );
    assert_eq!(
        policy
            .activate_member(&strip, id(10), Some(id(4)))
            .unwrap()
            .action,
        GroupAction::Activate {
            group: id(10),
            member: id(4)
        }
    );
    let appearance = policy.appearance(&strip, id(10), Some(id(4))).unwrap();
    assert_eq!(appearance.member_count, Some(2));
    assert_eq!(appearance.representative, Some(id(4)));
    assert_eq!(policy.appearance(&strip, id(20), Some(id(5))), None);
    strip.tabs.retain(|tab| tab.id != id(4));
    assert_eq!(
        policy
            .activate_member(&strip, id(10), Some(id(4)))
            .unwrap()
            .action,
        GroupAction::Activate {
            group: id(10),
            member: id(3)
        }
    );
    assert_eq!(
        policy.ungroup(&strip, id(10)).unwrap().action,
        GroupAction::Ungroup { group: id(10) }
    );
    strip.single_selection = false;
    assert_eq!(policy.next_collapse(&strip), None);
}

#[test]
fn drag_presentation_is_opt_in_and_reorder_animation_requires_reordering() {
    let manifest = manifest(true).to_string();
    let parse = |drag: Value| {
        let mut payload = layout();
        payload["tabGroupPolicy"]["drag"] = drag;
        validate(manifest.as_bytes(), payload.to_string().as_bytes(), None)
    };
    let defaults = parse(json!({"dwellMs":250})).unwrap();
    assert_eq!(
        defaults.tab_group_policy().unwrap().drag_presentation(),
        Default::default()
    );
    assert!(parse(json!({"dwellMs":250,"animateMemberReorder":true})).is_err());
    let configured = parse(json!({
        "dwellMs":250, "reorderMembers":true,
        "holdOtherTabs":true, "animateMemberReorder":true
    }))
    .unwrap();
    let presentation = configured.tab_group_policy().unwrap().drag_presentation();
    assert!(presentation.hold_other_tabs && presentation.animate_member_reorder);
}

#[test]
fn large_tab_strip_up_to_512_tabs_and_saturated_group_count() {
    let policy = policy();
    let mut tabs = Vec::with_capacity(512);
    for i in 1..=300u32 {
        tabs.push(Tab {
            id: id(i),
            group: Some(id(1)),
            pinned: false,
            split: false,
        });
    }
    for i in 301..=512u32 {
        tabs.push(Tab {
            id: id(i),
            group: None,
            pinned: false,
            split: false,
        });
    }
    let large = TabGroupModel {
        revision: 1,
        active: id(1),
        tabs,
        groups: vec![Group {
            id: id(1),
            collapsed: false,
            named: false,
            saved: false,
        }],
        single_selection: true,
        editable: true,
    };
    assert!(large.valid());
    let appearance = policy.appearance(&large, id(1), Some(id(250))).unwrap();
    assert_eq!(appearance.representative, Some(id(250)));
    assert_eq!(appearance.member_count, Some(u8::MAX));
}
