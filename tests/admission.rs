//! What the store's design allows (docs/api.md, "Access"): its `relations.toml` read and declared under its
//! key to the account service its settings name, asked again while that service fails and not after it
//! refuses; and a unit's key let in to the routes where that service finds its unit holding what they ask.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use secret_store::admission::{Account, NAMESPACE, designed};
use secret_store::client::{Client, Failure};
use secret_store::settings::SettingsFile;
use secret_store::wire::{SecretAsk, SecretEncoding};
use serde_json::{Value, json};
use tokio::process::Command;

use crate::support::account::Account as StandIn;
use crate::support::{standing, standing_asking};

const PAUSE: Duration = Duration::from_millis(1);

/// A platform data root holding the store's key and the token the account service is asked with.
fn data_root() -> tempfile::TempDir {
  let root = tempfile::tempdir().expect("a test folder is made");
  std::fs::create_dir_all(root.path().join("env/identity")).expect("the key's folder");
  std::fs::write(root.path().join("env/identity/secret.token"), "key-of-the-store\n").expect("the key");
  std::fs::write(root.path().join("account.token"), "account-token\n").expect("the token");
  root
}

fn account(address: &str, root: &Path) -> Account {
  Account::new(address, "account-token", root.to_path_buf())
}

fn lines() -> Vec<Value> {
  designed()
    .expect("the relations read")
    .into_iter()
    .map(|line| {
      json!({ "subject": line.subject, "relation": line.relation, "object": line.object, "why": line.why })
    })
    .collect()
}

const HELD: &str = "key-the-design-lets-in";
const LINELESS: &str = "key-of-a-unit-with-no-line";
const UNKNOWN: &str = "key-of-no-unit";

/// The unit the design's own first line lets in.
fn designed_unit() -> String {
  let line = designed().expect("the relations read").remove(0);

  line.subject.strip_prefix("service:").expect("the subject is a unit").to_owned()
}

/// A stand-in knowing the two keys, the store's relations already declared to it.
async fn declared_to(root: &Path) -> StandIn {
  let unit = designed_unit();
  let stand_in = StandIn::knowing(&[], &[(HELD, &unit), (LINELESS, "lineless")]).await;
  account(&stand_in.address, root).declare(PAUSE).await;

  stand_in
}

fn client(base: &str, bearer: &str) -> Client {
  Client::new(base, bearer).expect("the address reads")
}

fn value() -> SecretAsk {
  SecretAsk {
    value: "a-value\n".to_owned(),
    replace: true,
    encoding: SecretEncoding::Text,
    fields: false,
  }
}

/// The status and code each route refuses the client with.
async fn refusals(client: &Client) -> Vec<(u16, String)> {
  let failures: [Result<(), Failure>; 6] = [
    client.health().await.map(drop),
    client.list("users/7").await.map(drop),
    client.space("users/7").await.map(drop),
    client.put("users/7", "card.token", &value()).await.map(drop),
    client.delete("users/7", "card.token").await,
    client.remove_space("users/7").await.map(drop),
  ];

  failures
    .into_iter()
    .map(|answered| {
      let failure = answered.expect_err("the call is refused");
      let said = failure.to_string();
      for carried in [HELD, LINELESS, UNKNOWN, "users/7", "card.token"] {
        assert!(!said.contains(carried), "a refusal carried {carried}: {said}");
      }

      (failure.status(), failure.code().to_owned())
    })
    .collect()
}

fn every_route(status: u16, code: &str) -> Vec<(u16, String)> {
  vec![(status, code.to_owned()); 6]
}

#[tokio::test]
async fn a_key_whose_unit_holds_the_line_reads_writes_and_removes() {
  let root = data_root();
  let stand_in = declared_to(root.path()).await;
  let standing = standing_asking(Some(account(&stand_in.address, root.path()))).await;
  let held = client(&standing.base, HELD);

  held.put("users/7", "card.token", &value()).await.expect("the write goes");
  assert_eq!(held.list("users/7").await.expect("the list answers").secrets.len(), 1);
  assert_eq!(held.space("users/7").await.expect("the space answers").files, 1);
  held.delete("users/7", "card.token").await.expect("the removal goes");
  held.remove_space("users/7").await.expect("the space is removed");

  let asked: Vec<Value> = ["editor", "viewer", "viewer", "editor", "editor"]
    .into_iter()
    .map(|relation| {
      json!({
        "key": HELD, "relation": relation, "object": "secret/space:*",
        "askedUnder": "key-of-the-store", "askedWith": "Bearer account-token",
      })
    })
    .collect();
  assert_eq!(stand_in.checks(), asked);

  // The health is an object of its own, which no line gives.
  assert_eq!(held.health().await.expect_err("no line on the health").status(), 403);
  assert_eq!(stand_in.checks().last().expect("asked")["object"], "secret/health:root");
}

#[tokio::test]
async fn a_key_with_no_line_and_a_key_of_no_unit_are_forbidden_every_route() {
  let root = data_root();
  let stand_in = declared_to(root.path()).await;
  let standing = standing_asking(Some(account(&stand_in.address, root.path()))).await;

  for key in [LINELESS, UNKNOWN] {
    assert_eq!(refusals(&client(&standing.base, key)).await, every_route(403, "forbidden"));
  }
  assert!(!standing.path("users/7", "card.token").exists(), "a refused write reached the folder");
}

#[tokio::test]
async fn an_unanswering_account_service_leaves_a_key_unchecked_and_the_token_let_in() {
  let root = data_root();
  let standing = standing_asking(Some(account("http://127.0.0.1:1", root.path()))).await;

  assert_eq!(refusals(&client(&standing.base, HELD)).await, every_route(503, "unchecked"));

  let token = standing.client().await;
  token.health().await.expect("the token is let in");
  token.put("users/7", "card.token", &value()).await.expect("the token writes");
}

#[tokio::test]
async fn a_store_standing_alone_takes_no_key() {
  let standing = standing().await;

  assert_eq!(refusals(&client(&standing.base, HELD)).await, every_route(401, "unauthorized"));
}

#[test]
fn every_line_gives_a_unit_something_of_the_stores_namespace_and_says_why() {
  let designed = designed().expect("the relations read");
  assert!(!designed.is_empty());

  for line in designed {
    assert!(line.object.starts_with(&format!("{NAMESPACE}/")), "{} is outside", line.object);
    assert!(line.subject.starts_with("service:"), "{} is no unit", line.subject);
    assert!(!line.why.trim().is_empty(), "{} has no why", line.object);
  }
}

#[tokio::test]
async fn the_relations_go_to_the_account_service_under_the_stores_key() {
  let stand_in = StandIn::stand(&[]).await;
  let root = data_root();

  account(&stand_in.address, root.path()).declare(PAUSE).await;

  let declared = stand_in.declared().await;
  assert_eq!(declared.len(), 1);
  assert_eq!(declared[0].key, "key-of-the-store");
  assert_eq!(declared[0].bearer, "Bearer account-token");
  assert_eq!(declared[0].lines, lines());
}

#[tokio::test]
async fn a_failing_account_service_is_asked_again() {
  let stand_in = StandIn::stand(&[503]).await;
  let root = data_root();

  let said = account(&stand_in.address, root.path()).declare(PAUSE).await;

  assert_eq!(stand_in.declared().await.len(), 2);
  assert!(said.starts_with("The relations declared"), "{said}");
}

#[tokio::test]
async fn a_refused_declaration_is_said_and_not_sent_again() {
  let stand_in = StandIn::stand(&[403]).await;
  let root = data_root();

  let said = account(&stand_in.address, root.path()).declare(PAUSE).await;

  assert_eq!(stand_in.declared().await.len(), 1);
  assert!(said.starts_with("The relations were not declared"), "{said}");
}

#[tokio::test]
async fn nothing_is_declared_where_the_store_holds_no_key() {
  let root = tempfile::tempdir().expect("a test folder is made");

  let said = account("http://127.0.0.1:1", root.path()).declare(PAUSE).await;

  assert!(said.starts_with("No relation is declared"), "{said}");
}

#[test]
fn settings_name_an_account_service_whole_or_not_at_all() {
  assert!(matches!(Account::of(&SettingsFile::default()), Ok(None)));

  let root = data_root();
  let whole = SettingsFile {
    account_url: Some("http://127.0.0.1:1".to_owned()),
    account_token_file: Some(root.path().join("account.token")),
    platform_data_root: Some(root.path().to_path_buf()),
    ..SettingsFile::default()
  };
  assert!(matches!(Account::of(&whole), Ok(Some(_))));

  for lacking in [
    SettingsFile {
      account_token_file: None,
      ..whole.clone()
    },
    SettingsFile {
      platform_data_root: None,
      ..whole.clone()
    },
    SettingsFile {
      account_token_file: Some(root.path().join("absent")),
      ..whole.clone()
    },
  ] {
    assert!(Account::of(&lacking).is_err(), "{lacking:?}");
  }
}

#[tokio::test]
async fn the_service_declares_as_it_starts_and_lets_the_designed_key_in() {
  let unit = designed_unit();
  let stand_in = StandIn::knowing(&[], &[(HELD, &unit)]).await;
  let free = std::net::TcpListener::bind("127.0.0.1:0")
    .and_then(|listener| listener.local_addr())
    .expect("a loopback port is free");
  let root = data_root();
  let shown = root.path().display();
  let settings = root.path().join("settings.toml");
  std::fs::write(
    &settings,
    format!(
      "listen = \"{free}\"\ndir = \"{shown}/env\"\ntoken_file = \"{shown}/account.token\"\n\
       account_url = \"{}\"\naccount_token_file = \"{shown}/account.token\"\nplatform_data_root = \"{shown}\"\n",
      stand_in.address
    ),
  )
  .expect("the settings are written");

  let _service = Command::new(env!("CARGO_BIN_EXE_bmo-secret"))
    .arg("--settings")
    .arg(&settings)
    .env_remove("SECRET_LISTEN")
    .env_remove("SECRET_DIR")
    .env_remove("SECRET_ROOT_SPACE")
    .env_remove("SECRET_TOKEN_FILE")
    .stderr(Stdio::null())
    .kill_on_drop(true)
    .spawn()
    .expect("the service starts");

  let declared = tokio::time::timeout(Duration::from_secs(30), stand_in.declared())
    .await
    .expect("the service declares");
  assert_eq!(declared[0].lines, lines());

  // The port is bound before the declaration is made, so the call waits for the routes and no longer.
  let held = client(&format!("http://{free}"), HELD);
  held.list("users/7").await.expect("the designed key is let in");
}
