//! The commands (docs/api.md, 「`health`」 and 「`ls`, `put` and `rm`」): the binary run against a standing
//! store, and what each leaves in the folder and prints.

use std::fs;
use std::process::{Output, Stdio};

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::support::{Standing, TOKEN, standing};

/// The binary's command against the standing store, told nothing by the environment of the test's runner.
fn command(standing: &Standing, args: &[&str]) -> Command {
  let mut command = Command::new(env!("CARGO_BIN_EXE_bmo-secret"));
  for (name, _) in std::env::vars_os() {
    if name.to_string_lossy().starts_with("SECRET_") {
      command.env_remove(name);
    }
  }
  command.args(args).args(["--address", &standing.base]).kill_on_drop(true);
  command
}

/// The command run with `input` as its standard input, to its end.
async fn run(standing: &Standing, args: &[&str], input: &str) -> Output {
  let mut child = command(standing, args)
    .args(["--token", TOKEN])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("the command starts");
  let mut stdin = child.stdin.take().expect("the input is piped");
  // A command that takes no input may end before the pipe is written.
  let _ = stdin.write_all(input.as_bytes()).await;
  drop(stdin);

  child.wait_with_output().await.expect("the command ends")
}

fn printed(output: &Output) -> String {
  assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
  String::from_utf8_lossy(&output.stdout).into_owned()
}

#[tokio::test]
async fn health_names_the_folder_with_a_token_file_under_the_home() {
  let standing = standing().await;
  let home = tempfile::tempdir().expect("a test folder is made");
  fs::write(home.path().join("token"), format!("{TOKEN}\n")).expect("the token is written");

  let ran = command(&standing, &["health", "--token-file", "~/token"])
    .env("HOME", home.path())
    .output()
    .await
    .expect("the command runs");

  assert!(printed(&ran).contains(&standing.dir.display().to_string()));
}

#[tokio::test]
async fn put_ls_and_rm_reach_the_store_and_show_no_value() {
  let standing = standing().await;
  let one = standing.dir.join("card.token");

  let put = printed(&run(&standing, &["put", "card.token"], "a-value-never-shown").await);
  assert!(!put.contains("a-value-never-shown"), "{put}");
  assert_eq!(fs::read_to_string(&one).expect("the file reads"), "a-value-never-shown\n");

  for empty in ["", "\n"] {
    let refused = run(&standing, &["put", "card.token"], empty).await;
    assert!(!refused.status.success(), "an empty value was taken");
    assert_eq!(fs::read_to_string(&one).expect("the file stands"), "a-value-never-shown\n");
  }

  let listed = printed(&run(&standing, &["ls"], "").await);
  assert!(listed.contains("card.token"), "{listed}");
  assert!(!listed.contains("a-value-never-shown"), "{listed}");

  printed(&run(&standing, &["rm", "card.token"], "").await);
  assert!(!one.exists());
  assert_eq!(
    fs::read_to_string(standing.dir.join("card.token.previous")).expect("the keeper reads"),
    "a-value-never-shown\n"
  );
}
