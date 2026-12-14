//! The unit, the health, the install and the deployment steps (docs/api.md, 「The deployed service」): they
//! name one binary, one settings file, one store folder, one root space and one token file, the unit asks
//! nothing but the release's own settings, and the account service is named in settings that lack it.

use std::fs;
use std::path::Path;
use std::process::Command;

use secret_store::settings::SettingsFile;

use crate::support;

use support::{ROOT, manifest};
use toml::Value;

const ROOT_FOLDER: &str = "bmo-secret";
const PREFERRED_PORT: &str = "127.0.0.1:3242";
const TOKEN_FILE: &str = "env/secret.token";

fn install() -> toml::Table {
  manifest(&Path::new(ROOT).join("install.toml"))
}

fn declaration() -> toml::Table {
  manifest(&Path::new(ROOT).join("testbed.toml"))
}

fn unit() -> String {
  std::fs::read_to_string(Path::new(ROOT).join("deploy/systemd/bmo-secret.service"))
    .expect("the unit reads")
}

/// The one line of a table array's first entry, by key.
fn line(table: &toml::Table, array: &str, key: &str) -> String {
  table
    .get(array)
    .and_then(Value::as_array)
    .and_then(|entries| entries.first())
    .and_then(|first| first.get(key))
    .and_then(Value::as_str)
    .unwrap_or_else(|| panic!("the declaration names {array} with a {key}"))
    .to_owned()
}

fn port_number(table: &toml::Table) -> i64 {
  table
    .get("port")
    .and_then(Value::as_array)
    .and_then(|entries| entries.first())
    .and_then(|first| first.get("number"))
    .and_then(Value::as_integer)
    .expect("the install names a port number")
}

#[test]
fn the_install_names_the_store_folder_the_token_and_the_settings_file() {
  let read = install();

  assert_eq!(read.get("install").and_then(Value::as_integer), Some(1));
  assert_eq!(line(&read, "port", "name"), "secret.server");
  assert_eq!(port_number(&read), 3242);
  assert_eq!(line(&read, "token", "name"), "secret.service");
  assert_eq!(line(&read, "token", "file"), TOKEN_FILE);
  assert_eq!(line(&read, "settings", "file"), format!("prefix:{ROOT_FOLDER}/data/settings.toml"));

  let text = read
    .get("settings")
    .and_then(Value::as_array)
    .and_then(|entries| entries.first())
    .and_then(|first| first.get("text"))
    .and_then(Value::as_str)
    .expect("the settings file has its text")
    .to_owned();
  let written: toml::Table = text.parse().expect("the settings text reads as the settings file's TOML");
  let mut keys: Vec<&String> = written.keys().collect();
  keys.sort();

  assert_eq!(
    keys,
    ["dir", "listen", "token_file"],
    "the settings file names only keys the service reads"
  );
  assert!(
    written["dir"].as_str().is_some_and(|dir| dir.ends_with("/env")),
    "the store is the deployment's own folder of files: {text}"
  );
  assert!(
    written["token_file"].as_str().is_some_and(|token| token.ends_with("secret.token")),
    "one token file stands in the settings and the install: {text}"
  );
  assert_eq!(written["dir"].as_str(), Some("{{data_root}}/env"), "the store is the deployment's env/");
  assert_eq!(
    written["token_file"].as_str(),
    Some("{{data_root}}/env/secret.token"),
    "one token file stands in the settings and the install: {text}"
  );
}

#[test]
fn the_declaration_runs_the_release_binary_and_waits_on_its_health() {
  let read = declaration();
  let deploy = read.get("deploy").and_then(Value::as_table).expect("the declaration deploys a service");
  let root = deploy.get("root").and_then(Value::as_str).expect("its root folder").to_owned();
  let binary = format!("{root}/deploy/bin/bmo-secret");

  assert_eq!(root, format!("~/.local/share/{ROOT_FOLDER}"));
  assert_eq!(deploy.get("data_root").and_then(Value::as_str), Some(&format!("{root}/data")[..]));
  assert_eq!(
    deploy.get("units").and_then(Value::as_array).map(|units| units.len()),
    Some(1),
    "the repository's one service"
  );
  assert_eq!(deploy.get("health").and_then(Value::as_str), Some(&format!("{binary} health")[..]));
  assert_eq!(
    read
      .get("build")
      .and_then(|build| build.get("binaries"))
      .and_then(Value::as_array)
      .map(|names| names.iter().filter_map(Value::as_str).collect::<Vec<_>>()),
    Some(vec!["bmo-secret"]),
    "one binary is built"
  );

  let steps: Vec<(&str, &str)> = read
    .get("deploy")
    .and_then(|deploy| deploy.get("step"))
    .and_then(Value::as_array)
    .expect("the deployment's steps")
    .iter()
    .map(|step| {
      (
        step.get("id").and_then(Value::as_str).expect("a step names itself"),
        step.get("command").and_then(Value::as_str).expect("a step runs a command"),
      )
    })
    .collect();
  let ids: Vec<&str> = steps.iter().map(|(id, _)| *id).collect();

  assert_eq!(
    ids,
    ["identity", "make-token", "settings", "account-settings", "link-unit-command"],
    "the steps the service needs, in order"
  );

  let token = steps.iter().find(|(id, _)| *id == "make-token").expect("the token step").1;
  assert!(token.contains(TOKEN_FILE), "the token step writes where the install names it: {token}");
  assert!(token.contains("umask 077"), "the token file is private: {token}");
  assert!(token.contains("[ ! -s"), "a token that stands is never replaced: {token}");
  assert!(
    !token.contains("echo") && !token.contains("printf '%s' \"$"),
    "the token step prints nothing of the token"
  );

  let settings = steps.iter().find(|(id, _)| *id == "settings").expect("the settings step").1;
  assert!(settings.contains(PREFERRED_PORT), "the settings name the preferred port: {settings}");
  assert!(
    settings.contains("secret.token") && settings.contains("/data/env\""),
    "the settings name the one token file in the deployment's own folder: {settings}"
  );
  assert!(
    settings.contains("[ ! -e \"$data/settings.toml\" ]"),
    "a settings file that stands is never rewritten"
  );

  let link = steps.iter().find(|(id, _)| *id == "link-unit-command").expect("the link step").1;
  assert!(
    link.contains("deploy/bin/bmo-secret") && link.contains("ln -sfn"),
    "the release binary is linked, not copied: {link}"
  );
  assert!(
    link.contains("command -v bmo"),
    "the link stands in the folder holding `bmo`, wherever that is: {link}"
  );
}

#[test]
fn the_unit_runs_the_release_binary_from_its_own_settings_and_drains_on_a_stop() {
  let read = unit();
  let root = format!("%h/.local/share/{ROOT_FOLDER}");

  assert!(
    read.contains(&format!("WorkingDirectory={root}/deploy")),
    "the unit works in its deploy tree"
  );
  assert!(
    read.contains(&format!("ExecStart={root}/deploy/bin/bmo-secret\n")),
    "the unit runs the release binary"
  );
  assert!(
    read.contains("TimeoutStopSec=infinity"),
    "a stop waits for the drain and never escalates"
  );
  assert!(
    !read.contains("Environment="),
    "the unit is given no setting of its own but the settings file"
  );
  assert!(!read.contains("--dir"), "the store folder comes from the settings, not the unit");

  let install = install();
  let declared = declaration();
  let deploy_root = declared
    .get("deploy")
    .and_then(|deploy| deploy.get("root"))
    .and_then(Value::as_str)
    .expect("the declaration's root folder")
    .to_owned();

  assert_eq!(root, deploy_root.replace('~', "%h"), "the unit and the declaration name one folder");
  assert!(
    line(&install, "settings", "file").contains(ROOT_FOLDER),
    "the install writes into that same data root"
  );
}

/// The command of the deployment step `id` names.
fn step(id: &str) -> String {
  declaration()["deploy"]["step"]
    .as_array()
    .into_iter()
    .flatten()
    .find(|step| step["id"].as_str() == Some(id))
    .and_then(|step| step["command"].as_str())
    .expect("the declaration holds the step")
    .to_owned()
}

/// The binary's `account-settings` over `file`, given an address, a token file and a data root.
fn name_account(file: &Path, address: &str) {
  let ran = Command::new(env!("CARGO_BIN_EXE_bmo-secret"))
    .args(["account-settings", "--account-url", address])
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

  name_account(&file, "http://127.0.0.1:4300");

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

  name_account(&file, "http://127.0.0.1:4300");
  assert_eq!(fs::read_to_string(&file).expect("the settings read"), filled);
}

#[test]
fn settings_stand_as_they_were_where_no_address_is_given() {
  let folder = tempfile::tempdir().expect("a test folder is made");
  let file = folder.path().join("settings.toml");
  let held = "listen = \"127.0.0.1:9123\"\n";
  fs::write(&file, held).expect("the settings are written");

  name_account(&file, "");

  assert_eq!(fs::read_to_string(&file).expect("the settings read"), held);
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

  let ran = Command::new("sh")
    .args(["-c", &step("account-settings")])
    .current_dir(home.path().join("release"))
    .env("HOME", home.path())
    .env_remove("BMO_DATA_DIR")
    .output()
    .expect("the step runs");

  assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
  assert_eq!(fs::read_to_string(data.join("settings.toml")).expect("the settings read"), held);
}
