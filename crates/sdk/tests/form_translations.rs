use bms_sdk::form_settings::validate_form_schema;
use serde_json::{json, Value};

fn document() -> Value {
    json!({
        "schemaVersion": 2,
        "groups": [{
            "label": "Appearance",
            "fields": [
                {"key":"theme","type":"choice","label":"Theme","hint":"Choose a theme",
                 "options":["light","dark"],"default":"light"},
                {"key":"accent","type":"color","label":"Accent","default":"#FFFFFF",
                 "presets":["#FFFFFF","#000000"]},
                {"key":"note","type":"text","label":"Note","placeholder":"Type here","max":20,"default":""}
            ]
        }],
        "translations": [{
            "locale": "pt-PT",
            "groupLabels": ["Aparência"],
            "fields": [
                {"key":"theme","label":"Tema","hint":"Escolha um tema","optionLabels":["Claro","Escuro"]},
                {"key":"accent","presetLabels":["Branco","Preto"]},
                {"key":"note","placeholder":"Escreva aqui"}
            ]
        }]
    })
}

fn validate(doc: &Value) -> Result<bms_sdk::form_settings::FormSchema, bms_sdk::SdkError> {
    validate_form_schema(&serde_json::to_vec(doc).unwrap())
}

#[test]
fn catalogs_preserve_canonical_values_and_legacy_documents() {
    let doc = document();
    let form = validate(&doc).unwrap();
    assert_eq!(form.document()["translations"], doc["translations"]);
    assert_eq!(form.default_value("theme"), Some(&json!("light")));
    assert_eq!(
        form.normalize_preview_value("theme", &json!("dark"))
            .unwrap(),
        json!("dark")
    );
    assert!(form
        .normalize_preview_value("theme", &json!("Escuro"))
        .is_err());
    let mut legacy = doc;
    legacy.as_object_mut().unwrap().remove("translations");
    assert!(validate(&legacy).is_ok());
}

#[test]
fn rejects_unknown_duplicate_invalid_and_privilege_shaped_translations() {
    for catalog in [
        json!({"locale":"xx","groupLabels":["Test"]}),
        json!({"locale":"pt-PT","groupLabels":["Too","many"]}),
        json!({"locale":"pt-PT","fields":[{"key":"missing","label":"Test"}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","optionLabels":["Only one"]}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","label":"One"},{"key":"theme","label":"Two"}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","label":"A\nB"}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","placeholder":"Not declared"}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","default":"dark"}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","options":["evil"]}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme","label":null}]}),
        json!({"locale":"pt-PT","fields":[{"key":"theme"}]}),
        json!({"locale":"pt-PT","fields":[]}),
        json!({"locale":"pt-PT","groupLabels":null}),
    ] {
        let mut doc = document();
        doc["translations"] = json!([catalog]);
        assert!(validate(&doc).is_err(), "accepted {doc}");
    }
    let mut doc = document();
    doc["translations"] = json!([doc["translations"][0], doc["translations"][0]]);
    assert!(validate(&doc).is_err());
    let mut doc = document();
    doc.as_object_mut().unwrap().remove("schemaVersion");
    assert!(validate(&doc).is_err());
}

#[test]
fn duplicate_json_fields_are_not_silently_overwritten() {
    let raw = r#"{"schemaVersion":2,"groups":[{"label":"G","fields":[{"key":"a","type":"boolean","label":"A","default":true}]}],"translations":[{"locale":"de","fields":[{"key":"a","label":"A","label":"B"}]}]}"#;
    assert!(validate_form_schema(raw.as_bytes()).is_err());
}
