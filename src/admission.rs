//! What the store's design allows (docs/api.md, "Access"): its `relations.toml`, declared to the account
//! service under the store's own key where the settings name one, and that service's answer to whether a
//! unit's key holds what a route asks.

use std::path::PathBuf;
use std::time::Duration;

use bmo_chain::{Chain, Designed, identity_key, read_designed};

use crate::settings::{SettingsFile, expanded};

/// The namespace of the store's objects and of its key.
pub const NAMESPACE: &str = "secret";

/// The relations the store's design holds, compiled in.
const RELATIONS: &str = include_str!("../relations.toml");

// How long one call to the account service waits, and how long a declaration waits before it asks again.
const ASK_WAIT: Duration = Duration::from_secs(10);
const DECLARE_PAUSE: Duration = Duration::from_secs(5);

/// The relations of the store's `relations.toml`.
pub fn designed() -> Result<Vec<Designed>, String> {
  read_designed(RELATIONS)
}

/// The account service the store declares to and asks.
#[derive(Clone)]
pub struct Account {
  chain: Chain,
  data_root: PathBuf,
}

impl Account {
  /// The account service at `address`, asked with `token`, the store's key read from under `data_root`.
  pub fn new(address: &str, token: &str, data_root: PathBuf) -> Self {
    Self {
      chain: Chain::new(address, token, NAMESPACE, ASK_WAIT)
        .with_road(bmo_app_transport::apply)
        .keyed(identity_key(&data_root, NAMESPACE).ok()),
      data_root,
    }
  }

  /// The account service the settings name; none where they name no address, and an error where they name one
  /// without the token it is asked with or the data root holding the store's key.
  pub fn of(settings: &SettingsFile) -> Result<Option<Self>, String> {
    let Some(address) =
      settings.account_url.as_deref().map(str::trim).filter(|address| !address.is_empty())
    else {
      return Ok(None);
    };
    let missing = |key: &str| format!("The settings name `account_url` and no `{key}`.");
    let file = settings.account_token_file.as_deref().ok_or_else(|| missing("account_token_file"))?;
    let root = settings.platform_data_root.as_deref().ok_or_else(|| missing("platform_data_root"))?;
    let file = expanded(file)?;
    let token = std::fs::read_to_string(&file)
      .map_err(|error| format!("The account service's token {} does not read: {error}.", file.display()))?;
    let token = token.trim();

    if token.is_empty() {
      return Err(format!("The account service's token {} holds no token.", file.display()));
    }

    Ok(Some(Self::new(address, token, expanded(root)?)))
  }

  /// Whether the unit behind `key` holds `relation` on `object`; an error where the account service does not
  /// answer. A key it does not know holds nothing.
  pub async fn holds(&self, key: &str, relation: &str, object: &str) -> Result<bool, String> {
    self.chain.check_caller(key, relation, object, None).await.map(|verdict| verdict.holds)
  }

  /// The declaration, asked again after `pause` while the account service is not reached or failing; answers
  /// the one line saying how it ended.
  pub async fn declare(&self, pause: Duration) -> String {
    let asked = designed().and_then(|relations| Ok((relations, identity_key(&self.data_root, NAMESPACE)?)));
    let (relations, key) = match asked {
      Ok(asked) => asked,
      Err(why) => return format!("No relation is declared: {why}."),
    };

    match self.chain.declare_when_answered(&key, &relations, pause).await {
      Ok(()) => format!("The relations declared to the account service: {}.", relations.len()),
      Err(why) => format!("The relations were not declared: {why}."),
    }
  }

  /// The declaration made in the background, so the start waits for none of it.
  pub fn declare_in_background(&self) {
    let account = self.clone();
    tokio::spawn(async move { eprintln!("{}", account.declare(DECLARE_PAUSE).await) });
  }
}
