//! The deployment steps run as a deployment runs them (docs/api.md, 「The deployed service」), in a home of
//! the test's own: the keys they make, the settings they write, and what they leave standing.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use secret_store::settings::SettingsFile;
use toml::Value;

use crate::support::{ROOT, manifest};

/// The command of the deployment step `id` names.
fn step(id: &str) -> String {
  manifest(&Path::new(ROOT).join("testbed.toml"))["deploy"]["step"]
    .as_array()
    .into_iter()
    .flatten()
    .find(|step| step["id"].as_str() == Some(id))
    .and_then(|step| step["command"].as_str())
    .expect("the declaration holds the step")
    .to_owned()
}

/// Runs the deployment step `id` names from `release`, with `home` as the only home and data root it can
/// reach.
fn run_step(id: &str, home: &Path, release: &Path) {
  let ran = Command::new("sh")
    .args(["-c", &step(id)])
    .current_dir(release)
    .env("HOME", home)
    .env_remove("BMO_DATA_DIR")
    .output()
    .expect("the step runs");

  assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
}

#[test]
fn the_steps_make_private_keys_and_the_installs_settings_and_leave_what_stands() {
  let home = tempfile::tempdir().expect("a test folder is made");
  let release = tempfile::tempdir().expect("a test folder is made");
  let platform = home.path().join(".local/share/bmo/data");
  let keys = [platform.join("env/identity/secret.token"), platform.join("env/secret.token")];
  let settings = home.path().join(".local/share/bmo-secret/data/settings.toml");
  let deploy = || {
    for id in ["identity", "make-token", "settings"] {
      run_step(id, home.path(), release.path());
    }
  };

  deploy();

  let made = keys.each_ref().map(|key| fs::read(key).expect("the key reads"));
  for (key, value) in keys.iter().zip(&made) {
    assert!(!value.is_empty(), "{}", key.display());
    let mode = fs::metadata(key).expect("the key stands").permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "{}", key.display());
  }

  let install = manifest(&Path::new(ROOT).join("install.toml"));
  let port = install["port"][0]["number"].as_integer().expect("the install names a port");
  let installed = install["settings"][0]["text"]
    .as_str()
    .expect("the install has the settings' text")
    .replace("{{data_root}}", &platform.display().to_string())
    .replace("{{port.secret.server}}", &port.to_string());
  assert_eq!(
    SettingsFile::read(&release.path().join("settings.toml")),
    Ok(toml::from_str(&installed).expect("the install's settings read"))
  );

  let chosen = "listen = \"127.0.0.1:9123\"\n";
  fs::write(&settings, chosen).expect("the settings are written");
  deploy();

  assert_eq!(keys.each_ref().map(|key| fs::read(key).expect("the key reads")), made);
  assert_eq!(fs::read_to_string(&settings).expect("the settings read"), chosen);
}

/// The binary's `account-settings` over `file`, given an address, a token file and a data root.
fn name_account(file: &Path) {
  let ran = Command::new(env!("CARGO_BIN_EXE_bmo-secret"))
    .args(["account-settings", "--account-url", "http://127.0.0.1:4300"])
    .args(["--account-token-file", "/given/token", "--platform-data-root", "/given"])
    .arg("--settings")
    .arg(file)
    .output()
    .expect("the binary runs");
  assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
}

#[test]
fn settings_are_given_the_account_keys_they_lack_and_keep_the_ones_they_hold() {
  let folder = tempfile::tempdir().expect("a test folder is made");
  let file = folder.path().join("settings.toml");
  let held = "# chosen\nlisten = \"127.0.0.1:9123\"\naccount_url = \"http://127.0.0.1:9\"";
  fs::write(&file, held).expect("the settings are written");

  name_account(&file);

  let filled = fs::read_to_string(&file).expect("the settings read");
  assert!(filled.starts_with(&format!("{held}\n")), "{filled}");
  assert_eq!(
    SettingsFile::read(&file),
    Ok(SettingsFile {
      listen: Some("127.0.0.1:9123".parse().expect("an address")),
      account_url: Some("http://127.0.0.1:9".to_owned()),
      account_token_file: Some("/given/token".into()),
      platform_data_root: Some("/given".into()),
      ..SettingsFile::default()
    })
  );

  name_account(&file);
  assert_eq!(fs::read_to_string(&file).expect("the settings read"), filled);
}

#[test]
fn the_account_step_leaves_a_machine_with_no_account_service_standing_alone() {
  let home = tempfile::tempdir().expect("a test folder is made");
  let data = home.path().join(".local/share/bmo-secret/data");
  let release = home.path().join("release/bin");
  fs::create_dir_all(&data).expect("the data root");
  fs::create_dir_all(&release).expect("the release");
  std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_bmo-secret"), release.join("bmo-secret"))
    .expect("the binary is linked");
  let held = "listen = \"127.0.0.1:9123\"\n";
  fs::write(data.join("settings.toml"), held).expect("the settings are written");

  run_step("account-settings", home.path(), &home.path().join("release"));

  assert_eq!(fs::read_to_string(data.join("settings.toml")).expect("the settings read"), held);
}
