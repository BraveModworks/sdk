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

#[test]
fn high_tab_count_compressed_layout_keeps_bounds_and_order() {
    use bms_sdk::row_layout::{plan_rows, plan_rows_compressed, RowIntent, RowItem};

    let package = package(
        policy(json!([{"group":"activeGroup","minMembers":2,"row":1}])),
        true,
    )
    .unwrap();
    let rule = package.row_policy().unwrap();

    // 1 header + 300 active-group tabs + 200 ungrouped tabs = 501 visible items.
    let mut items = Vec::with_capacity(501);
    items.push(RowMember(96, 96, PRIMARY_ONLY | GROUP_HEADER, 1));
    for i in 0..300 {
        items.push(RowMember(200, 32, if i == 0 { ACTIVE } else { 0 }, 1));
    }
    for _ in 0..200 {
        items.push(RowMember(200, 32, 0, 0));
    }
    let crowded = RowModel {
        width_px: 1280,
        height_px: 34,
        gap_px: 0,
        row_gap_px: 0,
        items,
    };
    assert!(crowded.valid());
    // Strict non-overlapping mode refuses because 300*32 > 1280.
    assert_eq!(rule.evaluate(&event(crowded.clone(), 1)), Ok(None));
    // Compressed overlap mode accepts and places the 300 active-group tabs on row 1.
    let intent = rule
        .evaluate_compressed(&event(crowded.clone(), 1))
        .unwrap()
        .unwrap();
    assert_eq!(intent.rows[0], 0);
    assert!(intent.rows[1..=300].iter().all(|&r| r == 1));
    assert!(intent.rows[301..].iter().all(|&r| r == 0));

    let row_intent = RowIntent {
        width_px: crowded.width_px,
        height_px: crowded.height_px,
        gap_px: crowded.gap_px,
        row_gap_px: crowded.row_gap_px,
        row_count: 2,
        items: crowded
            .items
            .iter()
            .zip(&intent.rows)
            .enumerate()
            .map(|(i, (m, &row))| RowItem {
                id: i as u32 + 1,
                row,
                preferred_width_px: m.0,
                min_width_px: m.1,
            })
            .collect(),
    };
    assert!(plan_rows(&row_intent).is_err());
    let plan = plan_rows_compressed(&row_intent).unwrap();
    assert_eq!(plan.height_px, 68);
    for row in 0..=1u8 {
        let row_rects: Vec<_> = plan.placements.iter().filter(|p| p.row == row).collect();
        assert_eq!(row_rects[0].x, 0);
        for pair in row_rects.windows(2) {
            assert!(pair[1].x >= pair[0].x);
            assert!(pair[1].x <= pair[0].x + pair[0].width);
        }
        for rect in &row_rects {
            assert!(u32::from(rect.x) + u32::from(rect.width) <= u32::from(crowded.width_px));
        }
    }
}
