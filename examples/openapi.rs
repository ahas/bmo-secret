//! Prints the OpenAPI document the repository keeps (`docs/openapi.json`), which a test holds to what the
//! code writes: `cargo run --example openapi > docs/openapi.json`.

fn main() {
  let document = secret_store::openapi::document();

  println!(
    "{}",
    serde_json::to_string_pretty(&document).expect("the document is JSON it can write")
  );
}
