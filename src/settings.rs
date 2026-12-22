//! The settings file (docs/api.md, 「The settings file」): the address the service listens on and its
//! commands reach it at, the folder the store keeps, the key naming that folder as a space, the file holding
//! the bearer token and the account service — read by the service and by `health`, `ls`, `put` and `rm` alike.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The file a release's binary reads where none is named, in the folder above the binary's own.
const BESIDE_THE_RELEASE: &str = "settings.toml";

/// The key naming the store's own folder as a space, where the settings name none.
pub const DEFAULT_ROOT_SPACE: &str = "root";

/// What a settings file holds, each key optional.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsFile {
  /// The IP address and port the service listens on and is reached at.
  pub listen: Option<SocketAddr>,
  /// The folder the store keeps.
  pub dir: Option<PathBuf>,
  /// The key naming that folder as a space.
  pub root_space: Option<String>,
  /// The file holding the bearer token.
  pub token_file: Option<PathBuf>,
  /// The account service's address, which the store declares its relations to; the store stands alone where
  /// none is named.
  pub account_url: Option<String>,
  /// The file holding the token the account service is asked with.
  pub account_token_file: Option<PathBuf>,
  /// The platform's data root, whose `env/identity` folder holds the store's key.
  pub platform_data_root: Option<PathBuf>,
}

impl SettingsFile {
  /// The settings of the file named, which must read; else those of the file beside the running binary's
  /// release where it stands; else none.
  pub fn find(named: Option<&Path>) -> Result<Self, String> {
    match named {
      Some(file) => Self::read(file),
      None => match beside_the_release().filter(|file| file.is_file()) {
        Some(file) => Self::read(&file),
        None => Ok(Self::default()),
      },
    }
  }

  /// The settings a file holds; refused where it does not read or is not of the file's shape.
  pub fn read(file: &Path) -> Result<Self, String> {
    let text = std::fs::read_to_string(file)
      .map_err(|error| format!("The settings file {} does not read: {error}.", file.display()))?;
    toml::from_str(&text).map_err(|error| {
      format!("The settings file {} is not the secret store's settings: {error}", file.display())
    })
  }
}

/// A path as written, a leading `~/` read as the home of the user the command runs as; a path naming the
/// home where no home is known is refused, since it stands nowhere.
pub fn expanded(path: &Path) -> Result<PathBuf, String> {
  let written = path.to_string_lossy();

  let Some(rest) = written.strip_prefix("~/") else {
    return Ok(path.to_path_buf());
  };

  let home = std::env::var_os("HOME").filter(|home| !home.is_empty()).ok_or_else(|| {
    format!("the path {} names the home of the user and no home is known", path.display())
  })?;

  Ok(PathBuf::from(home).join(rest))
}

/// The token a file holds, its path read as `expanded` reads it and its surrounding space trimmed; refused
/// where it does not read or holds none. The sentence names the file and never what stands in it.
pub fn token_in(file: &Path) -> Result<String, String> {
  let file = expanded(file)?;
  let token = std::fs::read_to_string(&file)
    .map_err(|error| format!("The token file {} does not read: {error}.", file.display()))?;
  let token = token.trim();

  if token.is_empty() {
    return Err(format!("The token file {} holds no token.", file.display()));
  }

  Ok(token.to_owned())
}

/// `settings.toml` in the folder above the one holding the running binary, its path read with every link
/// resolved.
fn beside_the_release() -> Option<PathBuf> {
  let binary = std::env::current_exe().ok()?.canonicalize().ok()?;
  Some(binary.parent()?.parent()?.join(BESIDE_THE_RELEASE))
}
