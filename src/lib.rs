//! The secret store: the deployment's folder of secret files, one file per name, one space per opaque
//! owner key (`docs/store.md`, `docs/api.md`). The service answers what stands under a name — its size, its
//! time and the keys of its lines — and never the value itself; a value is written and then read by whoever
//! opens the file. The one unit it calls is the account service its settings name, to which it declares what
//! its design allows and which it asks about a unit's key; it holds no organisation, and the key naming a
//! space is a word the caller hands.

pub mod account_settings;
pub mod admission;
pub mod client;
pub mod openapi;
pub mod refusal;
pub mod routes;
pub mod service;
pub mod settings;
pub mod space;
pub mod stop;
pub mod store;
pub mod terminal;
pub mod wire;

/// The version the health route and the command's `--version` answer: the set's version the build was made
/// at, which the testbed hands the build as `BMO_VERSION`, else the manifest's placeholder (bmo-chat's
/// `docs/conventions.md`, 「Versions」).
pub const VERSION: &str = match option_env!("BMO_VERSION") {
  Some(version) => version,
  None => env!("CARGO_PKG_VERSION"),
};

/// What the service is called, in its own lines and in the machine's.
pub const UNIT: &str = "bmo-secret";
