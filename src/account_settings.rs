//! The account service named in settings that lack it (docs/api.md, "The settings file"): each missing key
//! appended, a set one kept.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::settings::SettingsFile;

/// What the settings are to name where they do not: each value as given, an empty one as not given.
pub struct Given<'a> {
  pub account_url: &'a str,
  pub account_token_file: &'a str,
  pub platform_data_root: &'a str,
}

/// Fills the account service's keys the settings lack, and says each thing done or left. Nothing is written
/// where the settings would name the account service with no token file or data root to go with it.
pub fn fill(file: &Path, given: &Given<'_>) -> Result<Vec<String>, String> {
  let shown = file.display();
  let held = SettingsFile::read(file)?;
  let lacking: Vec<(&str, &str)> = [
    ("account_url", held.account_url.is_some(), given.account_url),
    ("account_token_file", held.account_token_file.is_some(), given.account_token_file),
    ("platform_data_root", held.platform_data_root.is_some(), given.platform_data_root),
  ]
  .into_iter()
  .filter(|(_, held, _)| !held)
  .map(|(key, _, value)| (key, value.trim()))
  .collect();

  if lacking.is_empty() {
    return Ok(Vec::new());
  }

  if let Some((key, _)) = lacking.iter().find(|(_, value)| value.is_empty()) {
    return Ok(vec![format!("{shown} is left as it is: no `{key}` is given.")]);
  }

  append(file, &lacking).map_err(|why| format!("The settings file {shown} cannot be written: {why}."))?;

  Ok(lacking.iter().map(|(key, _)| format!("`{key}` is added to {shown}.")).collect())
}

/// The keys written after the file's own text, through a temporary file that replaces it whole.
fn append(file: &Path, added: &[(&str, &str)]) -> Result<(), String> {
  let failed = |why: std::io::Error| why.to_string();
  let target = file.canonicalize().map_err(failed)?;
  let mut text = fs::read_to_string(&target).map_err(failed)?;

  if !text.is_empty() && !text.ends_with('\n') {
    text.push('\n');
  }

  for (key, value) in added {
    // A JSON string is a TOML basic string.
    text.push_str(&format!("{key} = {}\n", Value::from(*value)));
  }

  toml::from_str::<SettingsFile>(&text).map_err(|why| why.to_string())?;
  let temporary = target.with_extension("toml.new");
  let mode = fs::metadata(&target).map_err(failed)?.permissions();
  fs::write(&temporary, text).map_err(failed)?;
  fs::set_permissions(&temporary, mode).map_err(failed)?;
  fs::rename(&temporary, &target).map_err(failed)
}
