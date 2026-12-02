//! A refusal (docs/api.md, 「Wire format」): a status, a kebab-case code a caller matches on, and one
//! English sentence saying what was wrong. A refusal about a name or a space key does not repeat it, since a
//! value pasted into the wrong box would be repeated with it, and nothing here carries a value.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use schemars::JsonSchema;
use serde::Serialize;

/// The body every refusal answers.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Refused {
  /// The code a caller matches on.
  pub code: &'static str,
  /// One English sentence saying what was wrong; never a value, a name or a key.
  pub error: String,
}

/// A call that will not be answered.
#[derive(Debug)]
pub struct Refusal {
  pub status: StatusCode,
  pub code: &'static str,
  pub detail: String,
}

/// The code a status carries where nothing closer is named.
fn code_of(status: StatusCode) -> &'static str {
  match status {
    StatusCode::BAD_REQUEST => "bad-request",
    StatusCode::UNAUTHORIZED => "unauthorized",
    StatusCode::FORBIDDEN => "forbidden",
    StatusCode::NOT_FOUND => "not-found",
    StatusCode::CONFLICT => "conflict",
    StatusCode::SERVICE_UNAVAILABLE => "not-ready",
    _ => "failed",
  }
}

impl Refusal {
  pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
    Self {
      status,
      code: code_of(status),
      detail: detail.into(),
    }
  }

  /// The same refusal under a closer code.
  pub fn coded(mut self, code: &'static str) -> Self {
    self.code = code;
    self
  }

  pub fn bad(detail: impl Into<String>) -> Self {
    Self::new(StatusCode::BAD_REQUEST, detail)
  }

  pub fn forbidden(detail: impl Into<String>) -> Self {
    Self::new(StatusCode::FORBIDDEN, detail)
  }

  pub fn absent(detail: impl Into<String>) -> Self {
    Self::new(StatusCode::NOT_FOUND, detail)
  }

  pub fn conflict(detail: impl Into<String>) -> Self {
    Self::new(StatusCode::CONFLICT, detail)
  }

  /// The refusal that a folder, a file or a move could not be done, said without the name it was about.
  pub fn failed(what: &str, why: &std::io::Error) -> Self {
    Self::new(StatusCode::INTERNAL_SERVER_ERROR, format!("{what}: {why}"))
  }
}

impl IntoResponse for Refusal {
  fn into_response(self) -> Response {
    (
      self.status,
      Json(Refused {
        code: self.code,
        error: self.detail,
      }),
    )
      .into_response()
  }
}
