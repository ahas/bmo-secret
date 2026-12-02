//! The bodies and the answers (docs/api.md, 「Wire format」, 「Routes」): JSON with camelCase keys, times as
//! one integer of epoch milliseconds ending in `At`. No type here holds a value: a write carries one, and it
//! is read out of the body at once and never answered, logged or printed.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `GET /health`: that the service stands, and where its store is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Health {
  pub ready: bool,
  /// The store's folder, as the settings name it: no secret's name and no value.
  pub dir: String,
}

/// One secret as the list answers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretEntry {
  /// The file's name.
  pub name: String,
  /// The file's size.
  pub bytes: i64,
  /// When it last changed, in epoch milliseconds.
  pub changed_at: i64,
  /// The keys before each `=` of its lines, in the order of the lines, repeats among them; answered only for
  /// a file of at most sixteen KiB of UTF-8 text whose every line carries an `=`, and absent for any other.
  /// What they mean is the caller's reading (docs/api.md, 「What stays the caller's」).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub keys: Option<Vec<String>>,
}

/// `GET /spaces/{spaceKey}/secrets`: every secret the space holds, in the order of their names. No page: a
/// space holds what its folder holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretList {
  pub secrets: Vec<SecretEntry>,
}

/// What a write answers, and what a list's row is beside its keys: a name, its size and its time, and
/// nothing else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretKept {
  pub name: String,
  pub bytes: i64,
  pub changed_at: i64,
}

/// How the value a write carries is written down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SecretEncoding {
  /// The text as it came.
  #[default]
  Text,
  /// Base64 of the standard alphabet, which is how a value that is not text travels.
  Base64,
}

/// The body of `PUT /spaces/{spaceKey}/secrets/{name}`. It carries a value, so its `Debug` says how many
/// bytes came and nothing of what they were.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretAsk {
  pub value: String,
  /// True where a name that stands may be replaced.
  #[serde(default)]
  pub replace: bool,
  #[serde(default)]
  pub encoding: SecretEncoding,
  /// True to lay the lines of `value` over the lines the name holds instead of writing it whole.
  #[serde(default)]
  pub fields: bool,
}

impl std::fmt::Debug for SecretAsk {
  fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    out
      .debug_struct("SecretAsk")
      .field("value_bytes", &self.value.len())
      .field("replace", &self.replace)
      .field("encoding", &self.encoding)
      .field("fields", &self.fields)
      .finish()
  }
}

/// `GET /spaces/{spaceKey}` and `DELETE /spaces/{spaceKey}`: the key as the call handed it, and how many
/// files the space holds — every file under its folder counted, a previous value and the deployment's own
/// file among them — which is none where the folder does not stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceKept {
  pub key: String,
  pub files: i64,
}
