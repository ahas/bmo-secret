//! The client (docs/api.md, 「Routes」): every route of the store, reached over HTTP at the address a caller's
//! settings name — on the machine's socket where the service answers beside that port, and on the address
//! everywhere else. It carries the contract and nothing of a caller's policy: no caller's words, no space
//! key of anyone's own, and no value kept beyond the one call that writes it.

use percent_encoding::{AsciiSet, utf8_percent_encode};
use reqwest::{Method, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::wire::{Health, SecretAsk, SecretKept, SecretList, SpaceKept};

/// A path segment: everything that is not a letter, a digit or one of `-`, `.`, `_` and `~` is written in
/// percent form, so a space key's `/` between its segments travels as `%2F` and a name carrying one cannot
/// reach another folder.
const SEGMENT: &AsciiSet =
  &percent_encoding::NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// What a call came to.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
  /// The service did not answer, or the call could not be made.
  #[error("the service did not answer: {0}")]
  Transport(#[from] reqwest::Error),
  /// The service refused: its status, its code and its sentence, which a caller passes on as it stands.
  #[error("{error}")]
  Refused {
    status: u16,
    code: String,
    error: String,
  },
  /// An answer that did not read as the contract says it does.
  #[error("the answer did not read as {what}")]
  BadBody { what: &'static str },
}

/// What a command of the client answers.
pub type Answer<T> = Result<T, Failure>;

impl Failure {
  /// The status a refusal came under, and none where the call never reached a refusal.
  pub fn status(&self) -> u16 {
    match self {
      Self::Refused { status, .. } => *status,
      _ => 0,
    }
  }

  /// The code a refusal carries, `transport` where the service never answered and `bad-body` where an answer
  /// did not read as the contract says it does.
  pub fn code(&self) -> &str {
    match self {
      Self::Refused { code, .. } => code,
      Self::Transport(_) => "transport",
      Self::BadBody { .. } => "bad-body",
    }
  }
}

/// The store, as one caller reaches it.
#[derive(Debug, Clone)]
pub struct Client {
  http: reqwest::Client,
  base: String,
  token: String,
}

impl Client {
  /// The client reaching the service at `address` — `http://` and an address, no trailing slash — with the
  /// bearer token every route takes.
  pub fn new(address: &str, token: impl Into<String>) -> Answer<Self> {
    let base = address.trim_end_matches('/').to_owned();

    Ok(Self {
      http: bmo_app_transport::client(&base)?,
      base,
      token: token.into(),
    })
  }

  /// `GET /health`.
  pub async fn health(&self) -> Answer<Health> {
    self.ask(Method::GET, "/health").await
  }

  /// `GET /spaces/{spaceKey}/secrets`.
  pub async fn list(&self, space: &str) -> Answer<SecretList> {
    self.ask(Method::GET, &format!("/spaces/{}/secrets", segment(space))).await
  }

  /// `PUT /spaces/{spaceKey}/secrets/{name}`: the value written, and whether the name was made (`false`) or
  /// a value it held was replaced (`true`).
  pub async fn put(&self, space: &str, name: &str, ask: &SecretAsk) -> Answer<(bool, SecretKept)> {
    let path = format!("/spaces/{}/secrets/{}", segment(space), segment(name));
    let (status, kept) = self.answered(Method::PUT, &path, ask).await?;

    Ok((status == StatusCode::OK, kept))
  }

  /// `DELETE /spaces/{spaceKey}/secrets/{name}`.
  pub async fn delete(&self, space: &str, name: &str) -> Answer<()> {
    let path = format!("/spaces/{}/secrets/{}", segment(space), segment(name));

    self.empty(Method::DELETE, &path).await
  }

  /// `GET /spaces/{spaceKey}`.
  pub async fn space(&self, space: &str) -> Answer<SpaceKept> {
    self.ask(Method::GET, &format!("/spaces/{}", segment(space))).await
  }

  /// `DELETE /spaces/{spaceKey}`.
  pub async fn remove_space(&self, space: &str) -> Answer<SpaceKept> {
    self.ask(Method::DELETE, &format!("/spaces/{}", segment(space))).await
  }

  fn call(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
    self
      .http
      .request(method, format!("{}{path}", self.base))
      .header(reqwest::header::AUTHORIZATION, format!("Bearer {}", self.token))
  }

  /// A call with no body, answered with a body.
  async fn ask<T: DeserializeOwned>(&self, method: Method, path: &str) -> Answer<T> {
    let answer = self.call(method, path).send().await?;

    self.read(answer).await
  }

  /// A call carrying a body, answered with a body and the status it came under.
  async fn answered<T: DeserializeOwned, B: Serialize>(
    &self,
    method: Method,
    path: &str,
    body: &B,
  ) -> Answer<(StatusCode, T)> {
    let answer = self.call(method, path).json(body).send().await?;
    let status = answer.status();

    Ok((status, self.read(answer).await?))
  }

  /// A call answered with nothing.
  async fn empty(&self, method: Method, path: &str) -> Answer<()> {
    let answer = self.call(method, path).send().await?;

    if answer.status().is_success() {
      return Ok(());
    }

    Err(refused(answer.status(), answer.text().await?).await)
  }

  /// An answer read as the body its route states, or as the refusal it came to.
  async fn read<T: DeserializeOwned>(&self, answer: reqwest::Response) -> Answer<T> {
    let status = answer.status();

    if !status.is_success() {
      return Err(refused(status, answer.text().await?).await);
    }

    answer.json::<T>().await.map_err(|_| Failure::BadBody {
      what: "the contract says it does",
    })
  }
}

/// One segment of a path, as a call hands it.
fn segment(text: &str) -> String {
  utf8_percent_encode(text, SEGMENT).to_string()
}

/// The refusal the service answered, its code and sentence read off the body; a body that reads as neither
/// keeps the status and says that what came could not be read, with none of it repeated.
async fn refused(status: StatusCode, body: String) -> Failure {
  match serde_json::from_str::<RefusalBody>(&body) {
    Ok(read) => Failure::Refused {
      status: status.as_u16(),
      code: read.code,
      error: read.error,
    },
    Err(_) => Failure::BadBody {
      what: "a refusal, where the service answered an error",
    },
  }
}

/// The body a refusal answers.
#[derive(serde::Deserialize)]
struct RefusalBody {
  code: String,
  error: String,
}
