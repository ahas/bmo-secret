//! The OpenAPI document (docs/api.md, 「The contract」): the contract, written from the service's own types.
//! `docs/openapi.json` is what this module writes, and a test fails where the file and the code differ.

use schemars::JsonSchema;
use schemars::generate::SchemaGenerator;
use serde_json::{Map, Value, json};

use crate::refusal::Refused;
use crate::wire::{Health, SecretAsk, SecretKept, SecretList, SpaceKept};
use crate::{UNIT, VERSION};

/// The document as the repository keeps it.
pub fn document() -> Value {
  let mut generator = generator();
  let mut schemas = Map::new();
  let health = register::<Health>(&mut generator, &mut schemas, "Health");
  let list = register::<SecretList>(&mut generator, &mut schemas, "SecretList");
  let kept = register::<SecretKept>(&mut generator, &mut schemas, "SecretKept");
  let ask = register::<SecretAsk>(&mut generator, &mut schemas, "SecretAsk");
  let space = register::<SpaceKept>(&mut generator, &mut schemas, "SpaceKept");
  let refused = register::<Refused>(&mut generator, &mut schemas, "Refused");

  json!({
    "openapi": "3.1.0",
    "info": {
      "title": UNIT,
      "description": "The secret store: the deployment's folder of secret files, one space per opaque owner \
                      key. A value is written and never read back over HTTP: a route answers a name, its \
                      size, its time and the keys of its lines.",
      "version": VERSION,
    },
    "servers": [{ "url": "http://127.0.0.1:3242" }],
    "security": [{ "bearer": [] }],
    "tags": [
      { "name": "store", "description": "The health of the service and where its store stands" },
      { "name": "secrets", "description": "One space's secrets: listed, written, taken away" },
      { "name": "spaces", "description": "One space as a whole: how many files it holds, and its removal" },
    ],
    "paths": {
      "/health": {
        "get": {
          "tags": ["store"],
          "summary": "Whether the service stands, and where its store is",
          "responses": {
            "200": body(health.clone(), "The service stands."),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
          },
        },
      },
      "/spaces/{spaceKey}/secrets": {
        "get": {
          "tags": ["secrets"],
          "summary": "Every secret the space holds, in the order of their names",
          "description": "A space whose folder does not stand holds none. Each secret carries the keys of \
                          its lines where the whole file is small enough, is text, and has a line that \
                          carries an `=` on every line; what those keys mean is the caller's reading.",
          "parameters": [space_key()],
          "responses": {
            "200": body(list, "The space's secrets."),
            "400": refused_response(&refused),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
          },
        },
      },
      "/spaces/{spaceKey}/secrets/{name}": {
        "put": {
          "tags": ["secrets"],
          "summary": "A value written under a name, whole, and the one before kept",
          "description": "201 where the name was made and 200 where a value it held was replaced. The answer \
                          is the name, its size and its time, and nothing of the value.",
          "parameters": [space_key(), name()],
          "requestBody": body(ask, "The value and how to take it."),
          "responses": {
            "200": body(kept.clone(), "The name replaced."),
            "201": body(kept, "The name made."),
            "400": refused_response(&refused),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
            "409": refused_response(&refused),
          },
        },
        "delete": {
          "tags": ["secrets"],
          "summary": "The secret moved aside to `<name>.previous`",
          "parameters": [space_key(), name()],
          "responses": {
            "204": { "description": "The secret stood and was moved aside." },
            "400": refused_response(&refused),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
            "404": refused_response(&refused),
            "409": refused_response(&refused),
          },
        },
      },
      "/spaces/{spaceKey}": {
        "get": {
          "tags": ["spaces"],
          "summary": "How many files the space holds",
          "description": "Every file under the space's folder is counted, a previous value and the \
                          deployment's own file among them; none where the folder does not stand.",
          "parameters": [space_key()],
          "responses": {
            "200": body(space.clone(), "The key and its count."),
            "400": refused_response(&refused),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
            "409": refused_response(&refused),
          },
        },
        "delete": {
          "tags": ["spaces"],
          "summary": "The space removed whole, with how many files it held",
          "description": "The store's own folder is the deployment's and is refused.",
          "parameters": [space_key()],
          "responses": {
            "200": body(space, "The key and what was removed."),
            "400": refused_response(&refused),
            "401": refused_response(&refused),
            "403": refused_response(&refused),
            "503": refused_response(&refused),
            "409": refused_response(&refused),
          },
        },
      },
    },
    "components": {
      "securitySchemes": {
        "bearer": {
          "type": "http",
          "scheme": "bearer",
          "description": "The service's token, or, where the deployment names an account service, a unit's \
                          key whose relation to the route that service answers.",
        },
      },
      "schemas": schemas,
    },
  })
}

/// The one generator the document's schemas are taken from: OpenAPI's own schema dialect, every nested type
/// written out where it stands, so no schema is left pointing at a definition the document never keeps.
fn generator() -> SchemaGenerator {
  let mut settings = schemars::generate::SchemaSettings::openapi3();
  settings.inline_subschemas = true;

  settings.into_generator()
}

/// One type's schema, kept under `name` and answered by reference.
fn register<T: JsonSchema>(
  generator: &mut SchemaGenerator,
  schemas: &mut Map<String, Value>,
  name: &str,
) -> Value {
  schemas.insert(name.to_owned(), generator.subschema_for::<T>().to_value());

  json!({ "$ref": format!("#/components/schemas/{name}") })
}

fn body(schema: Value, description: &str) -> Value {
  json!({
    "content": { "application/json": { "schema": schema } },
    "description": description,
  })
}

fn refused_response(refused: &Value) -> Value {
  json!({
    "description": "The call is refused, with the code a caller matches on.",
    "content": { "application/json": { "schema": refused } },
  })
}

/// The key of the space the call works in: a path under the store's folder, written as one percent-encoded
/// segment (`docs/store.md`, 「The space keys」).
fn space_key() -> Value {
  json!({
    "name": "spaceKey",
    "in": "path",
    "required": true,
    "description": "The space's key, percent-encoded as one segment: the root key for the store's own \
                    folder, and every other key the path of its folder under it, so a `/` between two of \
                    its segments travels as `%2F`.",
    "schema": { "type": "string", "maxLength": 200 },
  })
}

/// The name of one secret, which is a plain file name and never a path.
fn name() -> Value {
  json!({
    "name": "name",
    "in": "path",
    "required": true,
    "description": "The secret's name, percent-encoded as one segment: a plain file name of letters, \
                    digits, `.`, `_` and `-`, beginning with no dot and not ending in `.previous`.",
    "schema": { "type": "string", "maxLength": 200 },
  })
}
