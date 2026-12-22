//! The OpenAPI document (docs/api.md, 「The contract」): the one the repository keeps is the one the code
//! writes.

use secret_store::openapi::document;

#[test]
fn the_kept_document_is_the_one_the_code_writes() {
  let kept = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/openapi.json")).unwrap();
  let written =
    serde_json::to_string_pretty(&document()).expect("the document is JSON it can write") + "\n";

  assert_eq!(
    kept, written,
    "docs/openapi.json differs from what the code writes; write it again with cargo run --example openapi \
     > docs/openapi.json"
  );
}
