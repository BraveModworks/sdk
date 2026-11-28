use bms_sdk::form_settings::{validate_form_schema, FormPreview, FormSchema};
use serde_json::{json, Value};

const SAMPLE: &[u8] =
    include_bytes!("../../../docs/mod-settings/examples/quiet-new-tab.settings.schema.json");

fn schema(fields: Value) -> Result<FormSchema, bms_sdk::SdkError> {
    validate_form_schema(
        &serde_json::to_vec(&json!({"groups":[{"label":"Example","fields":fields}]})).unwrap(),
    )
}

fn one(field: Value) -> Result<FormSchema, bms_sdk::SdkError> {
    schema(json!([field]))
}

#[test]
fn original_authoring_example_validates_all_twelve_control_kinds() {
    let form = validate_form_schema(SAMPLE).unwrap();
    assert_eq!(form.field_count(), 12);
    assert_eq!(form.default_value("showClock"), Some(&json!(true)));
    assert_eq!(form.default_value("accent"), Some(&json!("#FF5A00")));
    assert_eq!(form.default_value("wallpaper"), Some(&Value::Null));
    assert_eq!(form.show_if("clockSize"), Some("showClock"));
    let doc = form.document();
    assert_eq!(doc["groups"][0]["label"], "Clock");
    assert_eq!(doc["groups"][0]["fields"][0]["key"], "showClock");
}

#[test]
fn strict_json_rejects_duplicate_unknown_missing_and_null_properties() {
    let malformed = [
        r#"{"groups":[],"groups":[]}"#,
        r#"{"groups":[{"label":"G","label":"H","fields":[{"key":"a","type":"boolean","label":"A","default":true}]}]}"#,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","key":"b","type":"boolean","label":"A","default":true}]}]}"#,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true,"default":false}]}]}"#,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","type":"image","label":"A"}]}]}"#,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true,"hint":null}]}]}"#,
        r##"{"groups":[{"label":"G","fields":[{"key":"a","type":"color","label":"A","default":"#FFFFFF","presets":[{"label":"a","value":"#FFFFFF","value":"#000000"}]}]}]}"##,
        r##"{"groups":[{"label":"G","fields":[{"key":"a","type":"color","label":"A","default":"#FFFFFF","presets":[{"label":"a","value":"#FFFFFF","onclick":"x"}]}]}]}"##,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true,"step":1}]}]}"#,
        r#"{"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true,"onClick":"x"}]}]}"#,
        r#"{"$schema":42,"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true}]}]}"#,
    ];
    for input in malformed {
        assert!(
            validate_form_schema(input.as_bytes()).is_err(),
            "accepted malformed input: {input}"
        );
    }
    assert!(validate_form_schema(&vec![b' '; 65_537]).is_err());
}

#[test]
fn rejects_bad_dependencies_and_constraints() {
    for fields in [
        json!([{"key":"a","type":"boolean","label":"A","default":true},
            {"key":"a","type":"boolean","label":"B","default":false}]),
        json!([{"key":"a","type":"boolean","label":"A","default":true,"showIf":"b"},
            {"key":"b","type":"boolean","label":"B","default":true,"showIf":"a"}]),
        json!([{"key":"a","type":"boolean","label":"A","default":true,"showIf":"a"}]),
        json!([{"key":"a","type":"boolean","label":"A","default":true,"showIf":"missing"}]),
        json!([{"key":"a","type":"text","label":"A","default":"","max":5},
            {"key":"b","type":"boolean","label":"B","default":true,"showIf":"a"}]),
    ] {
        assert!(schema(fields.clone()).is_err(), "accepted {fields}");
    }
    let bad = [
        json!({"key":"a","type":"range","label":"A","min":0,"max":10,"step":4,"default":3}),
        json!({"key":"a","type":"number","label":"A","min":0,"max":10,"step":2,"default":3}),
        json!({"key":"a","type":"number","label":"A","min":0,"max":9007199254740992_u64,"default":1}),
        json!({"key":"a","type":"number","label":"A","min":5,"max":5,"default":5}),
        json!({"key":"a","type":"choice","label":"A","options":["x","x"],"default":"x"}),
        json!({"key":"a","type":"select","label":"A","source":"fonts","options":["x"],"default":"x"}),
        json!({"key":"a","type":"multi","label":"A","options":["x","y"],"minPick":2,"default":["x"]}),
        json!({"key":"a","type":"text","label":"A","max":5,"pattern":"[a-z]+","default":""}),
        json!({"key":"a","type":"text","label":"A","max":5,"pattern":"(","default":""}),
        json!({"key":"a","type":"color","label":"A","default":"#FFFFFF","presets":["#ffffff", "#FFFFFF"]}),
        json!({"key":"a","type":"shortcut","label":"A","default":["Ctrl","T"]}),
        json!({"key":"a","type":"list","label":"A","item":"site","maxItems":2,"default":["A.test","a.test"]}),
        json!({"key":"a","type":"list","label":"A","item":"site","max":2,"default":[]}),
        json!({"key":"a","type":"image","label":"A","default":"images/example.png"}),
        json!({"key":"a","type":"image","label":"A","default":null,"maxMb":21}),
        json!({"key":"a","type":"textarea","label":"A","max":5,"code":"html","default":""}),
    ];
    for field in bad {
        assert!(one(field.clone()).is_err(), "accepted {field}");
    }
}

#[test]
fn normalizes_values_and_refuses_invalid_values_without_silent_snapping() {
    let form = validate_form_schema(SAMPLE).unwrap();
    assert_eq!(
        form.normalize_preview_value("clockSize", &json!(80))
            .unwrap(),
        json!(80.0)
    );
    assert_eq!(
        form.normalize_preview_value("accent", &json!("#aa00bb"))
            .unwrap(),
        json!("#AA00BB")
    );
    assert_eq!(
        form.normalize_preview_value("links", &json!([" Docs.Example.com "]))
            .unwrap(),
        json!(["docs.example.com"])
    );
    assert_eq!(
        form.normalize_preview_value("focusKey", &json!(["Alt", "A"]))
            .unwrap(),
        json!(["Alt", "A"])
    );
    assert_eq!(
        form.normalize_preview_value("font", &json!("Inter"))
            .unwrap(),
        json!("Inter")
    );
    for (key, value) in [
        ("clockSize", json!(73)),
        ("clockSize", json!(128)),
        ("perRow", json!(2.5)),
        ("perRow", json!(9)),
        ("clockFmt", json!("invalid")),
        ("showOn", json!([])),
        ("showOn", json!(["New tabs", "New tabs"])),
        ("showClock", json!(1)),
        ("links", json!(["not a site"])),
        ("links", json!(["A.test", "a.test"])),
        ("focusKey", json!(["Ctrl", "T"])),
        ("focusKey", json!(["Alt", "Tab"])),
        ("focusKey", json!(["Alt", "Escape"])),
        ("focusKey", json!(["Shift", "Ctrl", "K"])),
        ("font", json!("unverified font")),
        ("wallpaper", json!("images/example.png")),
        ("wallpaper", json!("../../private.png")),
        ("css", json!(".clock {color:red}")),
        ("css", json!("@import 'https://example.test/a.css';")),
        ("missing", json!(true)),
    ] {
        assert!(
            form.normalize_preview_value(key, &value).is_err(),
            "accepted {key}: {value}"
        );
    }
    let text = one(
        json!({"key":"a","type":"text","label":"A","max":4,"pattern":"[a-z]+","default":"abc"}),
    )
    .unwrap();
    assert_eq!(
        text.normalize_preview_value("a", &json!("abcd")).unwrap(),
        json!("abcd")
    );
    for value in [json!(""), json!("abcde"), json!("1abc"), json!("ab\nc")] {
        assert!(text.normalize_preview_value("a", &value).is_err());
    }
}

#[test]
fn preview_keeps_overrides_when_dependencies_are_disabled_and_resets_to_defaults() {
    let form = validate_form_schema(SAMPLE).unwrap();
    let mut preview = FormPreview::new(&form);
    assert!(preview.is_editable("clockSize").unwrap());
    preview.set("clockSize", &json!(80)).unwrap();
    assert!(preview.is_changed("clockSize"));
    preview.set("showClock", &json!(false)).unwrap();
    assert!(!preview.is_editable("clockSize").unwrap());
    assert!(preview.set("clockSize", &json!(84)).is_err());
    assert_eq!(preview.value("clockSize"), Some(&json!(80.0)));
    preview.set("showClock", &json!(true)).unwrap();
    assert!(preview.is_editable("clockSize").unwrap());
    assert!(!preview.is_changed("showClock"));
    preview.set("accent", &json!("#ff5a00")).unwrap();
    assert!(!preview.is_changed("accent"));
    preview.reset("clockSize").unwrap();
    assert_eq!(preview.value("clockSize"), Some(&json!(72.0)));
    preview.set("perRow", &json!(5)).unwrap();
    assert!(preview.is_changed("perRow"));
    assert!(preview.set("perRow", &json!(20)).is_err());
    assert_eq!(preview.value("perRow"), Some(&json!(5)));
    preview.reset_all();
    assert!(!preview.is_changed("perRow"));
    assert_eq!(preview.value("perRow"), Some(&json!(4)));
    assert!(preview.reset("unknown").is_err());
}

#[test]
fn dependency_chains_preserve_hidden_values_without_allowing_edits() {
    let form = schema(json!([
        {"key":"a","type":"boolean","label":"A","default":true},
        {"key":"b","type":"boolean","label":"B","default":true,"showIf":"a"},
        {"key":"c","type":"number","label":"C","default":1,"min":0,"max":5,"showIf":"b"}
    ]))
    .unwrap();
    let mut preview = FormPreview::new(&form);
    preview.set("c", &json!(3)).unwrap();
    preview.set("a", &json!(false)).unwrap();
    assert!(!preview.is_editable("b").unwrap());
    assert!(!preview.is_editable("c").unwrap());
    assert_eq!(preview.value("c"), Some(&json!(3)));
    preview.reset("a").unwrap();
    assert!(preview.is_editable("c").unwrap());
}

#[test]
fn css_preview_values_are_validated_without_rendering() {
    let form = one(json!({
        "key": "css", "type": "textarea", "label": "Style",
        "code": "css", "max": 100, "default": "color: #123456"
    }))
    .unwrap();
    let mut preview = FormPreview::new(&form);
    let allowed = json!("background-color: #234567; font-size: 14px;");
    preview.set("css", &allowed).unwrap();
    assert_eq!(preview.value("css"), Some(&allowed));
    for rejected in [
        "background-image: url(https://example.test/p.png)",
        ".page { color: #FFFFFF; }",
        "color: #FFFFFF; color: #000000",
    ] {
        assert!(preview.set("css", &json!(rejected)).is_err());
        assert_eq!(preview.value("css"), Some(&allowed));
    }
    let too_long = format!("{}color: #123456", " ".repeat(100));
    assert!(preview.set("css", &json!(too_long)).is_err());
    preview.reset("css").unwrap();
    assert_eq!(preview.value("css"), Some(&json!("color: #123456")));
    assert!(one(json!({
        "key": "css", "type": "textarea", "label": "Style",
        "code": "css", "max": 100, "default": "color: var(--untrusted)"
    }))
    .is_err());
}
