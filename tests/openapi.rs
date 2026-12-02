//! The OpenAPI document (docs/api.md, 「The contract」): the one the repository keeps is the one the code
//! writes, and it states every route, the token every route takes and the bodies they carry.

use secret_store::openapi::document;

const ROUTES: [&str; 4] = [
  "/health",
  "/spaces/{spaceKey}",
  "/spaces/{spaceKey}/secrets",
  "/spaces/{spaceKey}/secrets/{name}",
];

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

#[test]
fn the_document_states_every_route_the_token_every_route_takes_and_no_value_anywhere() {
  let read = document();

  assert_eq!(read["openapi"], "3.1.0");
  assert_eq!(read["info"]["version"], env!("CARGO_PKG_VERSION"));
  assert_eq!(read["security"][0]["bearer"], serde_json::json!([]));
  assert_eq!(read["components"]["securitySchemes"]["bearer"]["scheme"], "bearer");

  let paths = read["paths"].as_object().expect("the paths are a map");
  let mut stated: Vec<&str> = paths.keys().map(String::as_str).collect();
  stated.sort_unstable();
  assert_eq!(stated, ROUTES);

  // The write takes a body and answers the name, its size and its time: no route answers a value.
  let put = &paths["/spaces/{spaceKey}/secrets/{name}"]["put"];
  assert!(put["requestBody"]["content"]["application/json"]["schema"].is_object());
  assert!(put["responses"]["200"]["content"]["application/json"]["schema"]["$ref"].is_string());
  assert!(put["responses"]["201"].is_object());

  let list = &paths["/spaces/{spaceKey}/secrets"]["get"];
  assert!(list["responses"]["200"]["content"]["application/json"]["schema"].is_object());

  // Every schema the document names is in it, and none of them holds a value's field.
  let schemas = read["components"]["schemas"].as_object().expect("the schemas are a map");
  let text = serde_json::to_string(&read).expect("the document is JSON");
  for name in schemas.keys() {
    assert!(
      text.contains(&format!("#/components/schemas/{name}")),
      "the schema {name} is never referred to"
    );
  }
  for named in ["SecretList", "SecretKept", "SecretAsk", "Health", "SpaceKept", "Refused"] {
    assert!(schemas.contains_key(named), "the document names no schema for {named}");
  }

  // A list's row states the name, its size, its time and the keys of its lines, and no route answers a
  // value; the write body is the one place a value stands.
  let row = schemas["SecretList"]["properties"]["secrets"]["items"]["properties"]
    .as_object()
    .expect("a list states its row's fields");
  assert!(
    row.contains_key("name") && row.contains_key("bytes") && row.contains_key("changedAt"),
    "a row states its name, its size and its time"
  );
  assert!(row.contains_key("keys"), "a row states the keys of its lines");
  assert!(!row.contains_key("value"), "a list answers a value");

  let kept = schemas["SecretKept"]["properties"].as_object().expect("a write states its fields");
  assert!(!kept.contains_key("value"), "a write answers a value");
  let body = schemas["SecretAsk"]["properties"].as_object().expect("the body states its fields");
  assert!(body.contains_key("value"), "the write body is asked for the value");
  assert!(
    body.contains_key("fields") && body.contains_key("replace"),
    "the body states how to write"
  );
}
