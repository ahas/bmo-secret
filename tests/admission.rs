//! What the store's design allows (docs/api.md, "Access"): its `relations.toml` read and declared under its
//! key to the account service its settings name, asked again while that service fails and not after it
//! refuses.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use secret_store::admission::{Account, NAMESPACE, designed};
use secret_store::settings::SettingsFile;
use serde_json::{Value, json};
use tokio::process::Command;

use crate::support::account::Account as StandIn;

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
async fn the_service_declares_as_it_starts() {
  let stand_in = StandIn::stand(&[]).await;
  let root = data_root();
  let shown = root.path().display();
  let settings = root.path().join("settings.toml");
  std::fs::write(
    &settings,
    format!(
      "listen = \"127.0.0.1:0\"\ndir = \"{shown}/env\"\ntoken_file = \"{shown}/account.token\"\n\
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
}
