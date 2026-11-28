use bms_sdk::form_settings::{image_reference_digest, validate_form_schema, FormPreview};
use serde_json::json;

#[test]
fn author_and_plain_edit_cannot_supply_an_image_reference() {
    let schema = validate_form_schema(br#"{"schemaVersion":2,"groups":[{"label":"Appearance","fields":[{"key":"image","type":"image","label":"Image","default":null},{"key":"text","type":"text","label":"Text","max":100,"default":""}]}]}"#).unwrap();
    let value = json!(format!("image:{}", "a".repeat(64)));
    let mut preview = FormPreview::new(&schema);
    assert_eq!(schema.image_max_bytes("image"), Some(5 * 1024 * 1024));
    assert!(preview.set("image", &value).is_err());
    assert!(preview.set_image_reference("text", &value).is_err());
    assert!(preview
        .set_image_reference("image", &json!("../image.png"))
        .is_err());
    preview.set_image_reference("image", &value).unwrap();
    assert!(image_reference_digest(preview.value("image").unwrap()).is_some());
    let saved = preview.into_overrides();
    assert!(FormPreview::restore(&schema, saved.iter().map(|(k, v)| (k.as_str(), v))).is_ok());
    assert!(FormPreview::restore(&schema, [("image", &json!("../image.png"))]).is_err());
    assert!(validate_form_schema(br#"{"schemaVersion":2,"groups":[{"label":"A","fields":[{"key":"image","type":"image","label":"Image","default":"image:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}]}"#).is_err());
}
