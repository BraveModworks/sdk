use bms_sdk::{
    hooks::{BrowserHookEvent, HookError},
    rows::{RowMember, RowModel, ACTIVE, COLLAPSED_HEADER, GROUP_HEADER, PRIMARY_ONLY},
    validate, ValidatedMod,
};
use serde_json::{json, Value};

fn package(policy: Value, grant: bool) -> Result<ValidatedMod, bms_sdk::SdkError> {
    let capabilities = if grant {
        json!(["ui.layout.tabs", "ui.layout.rows"])
    } else {
        json!(["ui.layout.tabs"])
    };
    let manifest = json!({
        "schemaVersion":1, "id":"org.example.rows", "name":"Row rules",
        "version":"0.1.0", "sdk":">=0.1.0 <0.2.0",
        "entry":{"kind":"declarative","path":"layout.json"},
        "capabilities":capabilities,
        "slots":[{"id":"tab-strip","mode":"exclusive"}], "license":"MIT"
    });
    let layout = json!({"tabHeightPx":32,"tabGapPx":2,"rowPolicy":policy});
    validate(
        manifest.to_string().as_bytes(),
        layout.to_string().as_bytes(),
        None,
    )
}

fn policy(rules: Value) -> Value {
    json!({"version":1,"rules":rules})
}

fn model(active: usize, width: u16) -> RowModel {
    let mut items = vec![
        RowMember(80, 80, PRIMARY_ONLY, 0),
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER, 1),
        RowMember(140, 64, 0, 1),
        RowMember(140, 64, 0, 1),
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER, 2),
        RowMember(140, 64, 0, 2),
        RowMember(140, 64, 0, 2),
        RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER | COLLAPSED_HEADER, 3),
    ];
    items[active].2 |= ACTIVE;
    RowModel {
        width_px: width,
        height_px: 32,
        gap_px: 2,
        row_gap_px: 4,
        items,
    }
}

fn event(model: RowModel, revision: u64) -> BrowserHookEvent {
    BrowserHookEvent::TabStripRows {
        revision,
        model: Some(model),
    }
}

#[test]
fn active_group_rule_switches_rows_without_changing_native_membership() {
    let package = package(
        policy(json!([{"group":"activeGroup","minMembers":2,"row":1}])),
        true,
    )
    .unwrap();
    let rule = package.row_policy().unwrap();
    for (active, expected) in [
        (2, vec![0, 0, 1, 1, 0, 0, 0, 0]),
        (5, vec![0, 0, 0, 0, 0, 1, 1, 0]),
    ] {
        let intent = rule
            .evaluate(&event(model(active, 800), active as u64))
            .unwrap()
            .unwrap();
        assert_eq!(intent.rows, expected);
        assert_eq!(intent.revision, active as u64);
    }
    assert_eq!(rule.evaluate(&event(model(0, 800), 7)), Ok(None));
}

#[test]
fn ordered_generic_rules_can_choose_other_groups_and_more_than_two_rows() {
    let package = package(
        policy(json!([
            {"group":"activeGroup","minMembers":2,"row":2},
            {"group":"grouped","minMembers":2,"row":1},
            {"group":"any","minMembers":1,"row":0}
        ])),
        true,
    )
    .unwrap();
    let intent = package
        .row_policy()
        .unwrap()
        .evaluate(&event(model(2, 800), 4))
        .unwrap()
        .unwrap();
    assert_eq!(intent.rows, vec![0, 0, 2, 2, 0, 1, 1, 0]);
}

#[test]
fn unavailable_overflow_fixed_members_and_bad_revisions_fail_closed() {
    let package = package(
        policy(json!([{"group":"activeGroup","minMembers":2,"row":1}])),
        true,
    )
    .unwrap();
    let rule = package.row_policy().unwrap();
    assert_eq!(
        rule.evaluate(&BrowserHookEvent::TabStripRows {
            revision: 1,
            model: None
        }),
        Ok(None)
    );
    assert_eq!(rule.evaluate(&event(model(2, 120), 1)), Ok(None));
    assert_eq!(
        rule.evaluate(&event(model(2, 800), 0)),
        Err(HookError::InvalidObservation)
    );
    let mut fixed = model(2, 800);
    fixed.items[3] = RowMember(140, 140, PRIMARY_ONLY, 1);
    assert_eq!(rule.evaluate(&event(fixed, 2)), Ok(None));
}

#[test]
fn declaration_and_strict_bounds_are_mandatory() {
    let valid = policy(json!([{"group":"activeGroup","minMembers":2,"row":1}]));
    assert!(package(valid.clone(), false).is_err());
    for bad in [
        Value::Null,
        json!({"version":2,"rules":valid["rules"]}),
        policy(json!([])),
        policy(json!([{"group":"activeGroup","minMembers":0,"row":1}])),
        policy(json!([{"group":"activeGroup","minMembers":33,"row":1}])),
        policy(json!([{"group":"activeGroup","minMembers":2,"row":4}])),
        policy(json!([{"group":"nativeSymbol","minMembers":2,"row":1}])),
        policy(json!([{"group":"any","minMembers":1,"row":0,"address":123}])),
        policy(json!(vec![
            json!({"group":"any","minMembers":1,"row":0});
            9
        ])),
    ] {
        assert!(package(bad, true).is_err());
    }
}
