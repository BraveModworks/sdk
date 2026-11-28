//! The existing required Rust CI checks include this documentation coverage gate.
#[path = "support/docs_contract.rs"]
mod contract;

use std::{fs, path::PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn author_contract_is_current() {
    let root = root();
    let actual = contract::generate(&root);
    let path = root.join("crates/sdk/docs/contract.json");
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(path).expect("generate the reviewed SDK contract"))
            .expect("invalid SDK documentation contract");
    assert_eq!(
        actual, saved,
        "SDK author contract changed. Review both locales and run the explicit contract refresh."
    );
}

// Never refresh automatically during normal CI. Review and commit both source and generated data.
#[test]
#[ignore = "explicit author documentation update only"]
fn refresh_author_contract() {
    let root = root();
    let data = contract::generate(&root);
    let mut bytes = serde_json::to_vec_pretty(&data).unwrap();
    bytes.push(b'\n');
    fs::write(root.join("crates/sdk/docs/contract.json"), bytes).unwrap();
}
