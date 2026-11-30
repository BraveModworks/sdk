use bms_sdk::{
    hooks::{BrowserHook, BrowserHookEvent, HookError},
    rows::{RowMember, RowModel, ACTIVE, GROUP_HEADER, PRIMARY_ONLY},
    validate,
};
use serde_json::json;

fn observation(width_px: u16) -> BrowserHookEvent {
    BrowserHookEvent::TabStripRows {
        revision: 17,
        model: Some(RowModel {
            width_px,
            height_px: 32,
            gap_px: 2,
            row_gap_px: 4,
            items: vec![
                RowMember(56, 56, PRIMARY_ONLY | GROUP_HEADER, 1),
                RowMember(140, 64, ACTIVE, 1),
                RowMember(140, 64, 0, 1),
            ],
        }),
    }
}

#[test]
fn semantic_hook_roundtrip_and_revision_bound_intent() {
    let event = observation(640);
    let bytes = serde_json::to_vec(&event).unwrap();
    let decoded: BrowserHookEvent = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(decoded, event);
    assert_eq!(decoded.hook(), BrowserHook::TabStripRows);
    let intent = decoded.claim_rows(vec![0, 1, 1]).unwrap();
    assert_eq!(
        serde_json::to_value(intent).unwrap(),
        json!({"revision":17,"rows":[0,1,1]})
    );
}

#[test]
fn rejects_unknown_hook_fields_and_raw_native_details() {
    for value in [
        json!({"hook":"arbitrary-symbol","revision":1,"model":null}),
        json!({"hook":"tab-strip.rows","revision":1,"model":null,"address":123}),
        json!({"hook":"tab-strip.rows","revision":1,"model":null,"symbol":"TabStrip::Layout"}),
    ] {
        assert!(serde_json::from_value::<BrowserHookEvent>(value).is_err());
    }
}

#[test]
fn unavailable_invalid_and_unfittable_observations_never_make_claims() {
    let unavailable = BrowserHookEvent::TabStripRows {
        revision: 18,
        model: None,
    };
    assert_eq!(unavailable.claim_rows(vec![]), Err(HookError::Unavailable));
    let invalid = BrowserHookEvent::TabStripRows {
        revision: 0,
        model: None,
    };
    assert_eq!(
        invalid.claim_rows(vec![]),
        Err(HookError::InvalidObservation)
    );
    for rows in [vec![1, 0, 0], vec![0, 2, 2], vec![0, 1], vec![0, 4, 4]] {
        assert_eq!(
            observation(640).claim_rows(rows),
            Err(HookError::InvalidAssignment)
        );
    }
    assert_eq!(
        observation(120).claim_rows(vec![0, 1, 1]),
        Err(HookError::InsufficientSpace)
    );
}

#[test]
fn hook_requires_an_explicit_package_declaration() {
    for declared in [false, true] {
        let capabilities = if declared {
            json!(["ui.layout.tabs", "ui.layout.rows"])
        } else {
            json!(["ui.layout.tabs"])
        };
        let manifest = json!({
            "schemaVersion":1,"id":"org.example.hooks","name":"Hooks",
            "version":"0.1.0","sdk":">=0.1.0 <0.2.0",
            "entry":{"kind":"declarative","path":"layout.json"},
            "capabilities":capabilities,
            "slots":[{"id":"tab-strip","mode":"exclusive"}],"license":"MIT"
        });
        let package = validate(
            manifest.to_string().as_bytes(),
            br#"{"tabHeightPx":32,"tabGapPx":2}"#,
            None,
        )
        .unwrap();
        assert_eq!(BrowserHook::TabStripRows.declared_by(&package), declared);
    }
}
