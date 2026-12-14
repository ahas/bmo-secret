//! The routes (docs/api.md, 「Routes」): the health of the service, and the list, the write, the removal and
//! the count of one space's secrets. Every one of them stands behind the bearer token or a unit's key
//! (docs/api.md, 「Access」), which the layer takes once for the whole boundary; each resolves the space key
//! the call hands to a folder under the store, and does its file work off the threads the calls are served on.
//! None of them answers a value, and none of them asks for one.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::Request;
use axum::extract::{Path as Segment, State};
use axum::http::{Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};

use crate::admission::Account;
use crate::refusal::Refusal;
use crate::space::Space;
use crate::stop::Stop;
use crate::store::{Store, Written};
use crate::wire::{Health, SecretAsk, SecretKept, SecretList, SpaceKept};

/// What every route needs: the store, the token every call is asked for, the account service a key is asked
/// of, the key naming the store's own folder, and the stop the drain begins on.
#[derive(Clone)]
pub struct Service {
  store: Arc<Store>,
  token: Arc<str>,
  account: Option<Account>,
  root_space: Arc<str>,
  stop: Arc<Stop>,
}

impl Service {
  pub fn new(store: Arc<Store>, token: impl Into<String>, root_space: impl Into<String>) -> Self {
    Self {
      store,
      token: Arc::from(token.into()),
      account: None,
      root_space: Arc::from(root_space.into()),
      stop: Arc::new(Stop::new()),
    }
  }

  /// The same service taking a unit's key too, asked of `account`; with none, the token alone lets a call in.
  #[must_use]
  pub fn asking(mut self, account: Option<Account>) -> Self {
    self.account = account;
    self
  }

  /// Where the store stands, as the health answer says.
  pub fn dir(&self) -> String {
    self.store.folder().display().to_string()
  }

  /// The space the key names, under the store's folder.
  fn space(&self, key: &str) -> Result<Space, Refusal> {
    Space::read(key, &self.root_space, self.store.folder())
  }

  /// The stop the serving loop hands its shutdown, so a signal closes the port and every call in flight is
  /// answered to its end.
  pub fn stop(&self) -> Arc<Stop> {
    self.stop.clone()
  }
}

type Shared = State<Service>;

/// The router every road answers on: the address configured and the machine's socket beside its port.
pub fn router(service: Service) -> Router {
  Router::new()
    .route("/health", get(health))
    .route("/spaces/{key}", get(space_info).delete(space_remove))
    .route("/spaces/{key}/secrets", get(list))
    .route("/spaces/{key}/secrets/{name}", put(write).delete(delete_secret))
    .fallback(no_such_route)
    .method_not_allowed_fallback(no_such_route)
    .layer(middleware::from_fn_with_state(service.clone(), bearer))
    .with_state(service)
}

/// Every route's bearer: the service's token, or, where the settings name an account service, the key of a
/// unit that holds what the route asks. A route added to the router above is behind it without asking, which
/// is why the check stands here and not in each handler.
async fn bearer(State(served): Shared, request: Request, next: Next) -> Response {
  let given = request
    .headers()
    .get(header::AUTHORIZATION)
    .and_then(|value| value.to_str().ok())
    .and_then(|value| value.strip_prefix("Bearer "));
  let Some(given) = given else {
    return Refusal::new(StatusCode::UNAUTHORIZED, "the request carries no bearer token").into_response();
  };

  if given != &*served.token {
    let Some(account) = &served.account else {
      return Refusal::new(StatusCode::UNAUTHORIZED, "the bearer token is not the service's")
        .into_response();
    };
    let (relation, object) = asked(request.method(), request.uri().path());

    match account.holds(given, relation, object).await {
      Ok(true) => {}
      Ok(false) => {
        return Refusal::forbidden("the key is no unit's, or its unit holds no relation to this route")
          .into_response();
      }
      Err(why) => {
        return Refusal::new(
          StatusCode::SERVICE_UNAVAILABLE,
          format!("the key could not be checked: {why}"),
        )
        .coded("unchecked")
        .into_response();
      }
    }
  }

  next.run(request).await
}

/// The relation a call asks of a key and the object it asks it on: a read views and every other method edits,
/// the health or the spaces as a whole, since whose space a key names is the caller's reading.
fn asked(method: &Method, path: &str) -> (&'static str, &'static str) {
  let relation = if method == Method::GET || method == Method::HEAD { "viewer" } else { "editor" };
  let object = if path == "/health" { "secret/health:root" } else { "secret/space:*" };

  (relation, object)
}

/// A path the boundary does not state, and a method a stated path does not take: both answered in the one
/// refusal shape, so no caller reads a page of HTML where a code was asked for.
async fn no_such_route() -> Refusal {
  Refusal::absent("no route of the store stands at the path the call asked, under the method it used")
}

/// `GET /health`: that the service stands, and where its store is.
async fn health(State(service): Shared) -> Json<Health> {
  Json(Health {
    ready: true,
    dir: service.dir(),
  })
}

/// `GET /spaces/{spaceKey}/secrets`: every secret the space holds, in the order of their names.
async fn list(State(service): Shared, Segment(key): Segment<String>) -> Answer<SecretList> {
  let space = service.space(&key)?;
  let store = service.store.clone();

  Ok(Json(SecretList {
    secrets: blocking(move || store.list(&space)).await?,
  }))
}

/// `GET /spaces/{spaceKey}`: whether the space stands and how many files it holds.
async fn space_info(State(service): Shared, Segment(key): Segment<String>) -> Answer<SpaceKept> {
  let space = service.space(&key)?;
  let store = service.store.clone();
  let files = blocking(move || store.files_in(&space)).await?;

  Ok(Json(SpaceKept { key, files }))
}

/// `DELETE /spaces/{spaceKey}`: the space removed whole, with how many files it held; the store's own folder
/// is refused.
async fn space_remove(State(service): Shared, Segment(key): Segment<String>) -> Answer<SpaceKept> {
  let space = service.space(&key)?;
  let store = service.store.clone();
  let files = blocking(move || store.remove_space(&space)).await?;

  Ok(Json(SpaceKept { key, files }))
}

/// `PUT /spaces/{spaceKey}/secrets/{name}`: a value written under a name. The body is read here rather than
/// by the routes' own reader, whose refusal repeats what did not read, so no refusal carries a value.
async fn write(
  State(service): Shared,
  Segment((key, name)): Segment<(String, String)>,
  body: Bytes,
) -> Result<(StatusCode, Json<SecretKept>), Refusal> {
  let space = service.space(&key)?;
  let ask: SecretAsk = serde_json::from_slice(&body).map_err(|_| {
    Refusal::bad("the body does not read as a secret's `value`, `replace?`, `encoding?` and `fields?`")
  })?;
  let value = bytes_of(&ask)?;
  let store = service.store.clone();

  let (kept, written) = blocking(move || {
    let value = if ask.fields { store.laid_over(&space, &name, &value)? } else { value };

    store.put(&space, &name, &value, ask.replace || ask.fields)
  })
  .await?;
  let status = match written {
    Written::Made => StatusCode::CREATED,
    Written::Replaced => StatusCode::OK,
  };

  Ok((status, Json(kept)))
}

/// `DELETE /spaces/{spaceKey}/secrets/{name}`: the secret moved aside to `<name>.previous`.
async fn delete_secret(
  State(service): Shared,
  Segment((key, name)): Segment<(String, String)>,
) -> Result<StatusCode, Refusal> {
  let space = service.space(&key)?;
  let store = service.store.clone();

  blocking(move || {
    store.remove(&space, &name)?;

    Ok(StatusCode::NO_CONTENT)
  })
  .await
}

/// The bytes a value carries under its encoding. A value that does not decode is refused naming nothing of
/// it.
pub fn bytes_of(ask: &SecretAsk) -> Result<Vec<u8>, Refusal> {
  use base64::Engine;

  match ask.encoding {
    crate::wire::SecretEncoding::Text => Ok(ask.value.clone().into_bytes()),
    crate::wire::SecretEncoding::Base64 => {
      base64::engine::general_purpose::STANDARD.decode(&ask.value).map_err(|_| {
        Refusal::bad("the value does not decode as base64 under the standard alphabet").coded("bad-value")
      })
    }
  }
}

/// What a route answers: an answer body, or the refusal the call came to.
type Answer<T> = Result<Json<T>, Refusal>;

// The store's work is the file system's, done off the threads the calls are served on.
async fn blocking<T: Send + 'static>(
  work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
  tokio::task::spawn_blocking(work).await.map_err(|why| {
    Refusal::new(StatusCode::INTERNAL_SERVER_ERROR, format!("the store's work did not finish: {why}"))
  })?
}
