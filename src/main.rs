//! The binary (docs/api.md, 「The binary」): with its settings from its arguments, its environment and its
//! settings file, serves the store's routes until SIGTERM or SIGINT drains it; or, started with a
//! subcommand, asks its health, lists a space's names, writes one value under one name at a terminal, or
//! takes one away. Every command that reaches the service does so over its routes, so a name written at a
//! terminal and a name written by a caller stand under one lock and one set of rules. `account-settings`
//! names the account service in the settings file instead.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Local as MachineZone, TimeZone as _};
use clap::{Args, Parser, Subcommand};
use futures_util::Stream;
use secret_store::account_settings::{self, Given};
use secret_store::admission::Account;
use secret_store::client::{Client, Failure};
use secret_store::routes::Service;
use secret_store::service::{self, Ended};
use secret_store::settings::{DEFAULT_ROOT_SPACE, SettingsFile, expanded};
use secret_store::store::Store;
use secret_store::terminal;
use secret_store::wire::{SecretAsk, SecretEncoding};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

/// How long a stop waits for the calls in flight (docs/api.md, 「The service」).
const DRAIN: Duration = Duration::from_secs(10);

// The settings the supervisor starts the service with: each an argument, or the environment where the
// argument is absent, or the settings file where neither names it. A subcommand stands in for the service,
// and the service's settings are then not asked for.
#[derive(Parser)]
#[command(version = secret_store::VERSION, about)]
struct Settings {
  #[command(subcommand)]
  command: Option<Command>,
  /// The settings file; `settings.toml` in the folder above the binary's own where absent. Named before or
  /// after the subcommand.
  #[arg(long = "settings", env = "SECRET_SETTINGS", global = true)]
  file: Option<PathBuf>,
  /// The IP address and port to listen on, on loopback; the settings' `listen` where absent.
  #[arg(long, env = "SECRET_LISTEN")]
  listen: Option<SocketAddr>,
  /// The folder the store keeps; the settings' `dir` where absent.
  #[arg(long, env = "SECRET_DIR")]
  dir: Option<PathBuf>,
  /// The key naming the store's own folder, which is the space a reading command works in where it names
  /// none; the settings' `root_space`, or `root`, where absent.
  #[arg(long, env = "SECRET_ROOT_SPACE")]
  root_space: Option<String>,
  /// The file holding the bearer token every route takes; the settings' `token_file` where absent.
  #[arg(long, env = "SECRET_TOKEN_FILE")]
  token_file: Option<PathBuf>,
}

/// Where a command reaches the service, and with which token.
#[derive(Args)]
struct Reach {
  /// The service's address; `http://` and the settings' `listen` where absent.
  #[arg(long, env = "SECRET_ADDRESS")]
  address: Option<String>,
  /// The bearer token itself.
  #[arg(long, env = "SECRET_TOKEN", hide_env_values = true)]
  token: Option<String>,
  /// The file holding the bearer token, where no token is given; the settings' `token_file` where absent.
  #[arg(long, env = "SECRET_TOKEN_FILE")]
  token_file: Option<PathBuf>,
}

/// Which space a command works in, and how it reaches the service.
#[derive(Args)]
struct At {
  #[command(flatten)]
  reach: Reach,
  /// The space's key; the store's own folder, named by the settings' `root_space`, where absent.
  #[arg(long, env = "SECRET_SPACE")]
  space: Option<String>,
}

#[derive(Subcommand)]
enum Command {
  /// Asks the service whether it stands, and says where its store is.
  Health(Reach),
  /// Lists the names of the secrets a space holds, with the time each last changed.
  Ls(At),
  /// Writes one value under one name, replacing what stands there and keeping it as the previous value.
  Put {
    #[command(flatten)]
    at: At,
    /// The secret's name: a plain file name of letters, digits, `.`, `_` and `-`.
    #[arg(value_name = "NAME")]
    name: String,
  },
  /// Takes one secret away, leaving the value it held as its previous value.
  Rm {
    #[command(flatten)]
    at: At,
    /// The secret's name.
    #[arg(value_name = "NAME")]
    name: String,
  },
  /// Names the account service in the settings file where it names none.
  AccountSettings {
    /// The account service's address.
    #[arg(long)]
    account_url: String,
    /// The file holding the token the account service is asked with.
    #[arg(long)]
    account_token_file: String,
    /// The platform's data root, whose `env/identity` folder holds the store's key.
    #[arg(long)]
    platform_data_root: String,
  },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
  let Settings {
    command,
    file: named,
    listen,
    dir,
    root_space,
    token_file,
  } = Settings::parse();
  let read = SettingsFile::find(named.as_deref());

  // The settings file is read once, by every command alike: where it is named and does not read, nothing
  // else is asked.
  let done = match read {
    Err(sentence) => Err(sentence),
    Ok(file) => match command {
      None => match service(listen, dir, root_space, token_file, file) {
        Err(sentence) => Err(sentence),
        Ok((listen, folder, root, token_file, account)) => {
          serve(listen, folder, root, &token_file, account).await
        }
      },
      Some(Command::AccountSettings {
        account_url,
        account_token_file,
        platform_data_root,
      }) => name_account(
        named.as_deref(),
        &Given {
          account_url: &account_url,
          account_token_file: &account_token_file,
          platform_data_root: &platform_data_root,
        },
      ),
      Some(Command::Health(reach)) => health(reach, root_space, file).await,
      Some(Command::Ls(at)) => list(at, root_space, file).await,
      Some(Command::Put { at, name }) => put(at, root_space, file, &name).await,
      Some(Command::Rm { at, name }) => remove(at, root_space, file, &name).await,
    },
  };

  match done {
    Ok(()) => ExitCode::SUCCESS,
    Err(sentence) => {
      eprintln!("{sentence}");
      ExitCode::FAILURE
    }
  }
}

/// The token a file holds, its surrounding space trimmed; refused where it does not read or holds none. The
/// sentence names the file and never what stands in it.
fn token_in(file: &Path) -> Result<String, String> {
  let token = std::fs::read_to_string(file)
    .map_err(|error| format!("The token file {} does not read: {error}.", file.display()))?;
  let token = token.trim();

  if token.is_empty() {
    return Err(format!("The token file {} holds no token.", file.display()));
  }

  Ok(token.to_owned())
}

/// Fills the named settings file with the account service it lacks, and prints each thing done or left.
fn name_account(file: Option<&Path>, given: &Given<'_>) -> Result<(), String> {
  let file = file.ok_or("No settings file is given: name it with --settings.")?;

  for line in account_settings::fill(file, given)? {
    println!("{line}");
  }

  Ok(())
}

/// The service's four settings, each from the command line or the environment where it names it, else from
/// the settings file, and the account service that file names.
fn service(
  listen: Option<SocketAddr>,
  dir: Option<PathBuf>,
  root_space: Option<String>,
  token_file: Option<PathBuf>,
  file: SettingsFile,
) -> Result<(SocketAddr, PathBuf, String, PathBuf, Option<Account>), String> {
  let account = Account::of(&file)?;
  let missing = |what: &str, argument: &str, key: &str| {
    format!("No {what} is given: name it with --{argument}, or as `{key}` in the settings file.")
  };
  let root = root_key(root_space, &file);
  let listen = listen.or(file.listen).ok_or_else(|| missing("listen address", "listen", "listen"))?;
  let dir = dir.or(file.dir).ok_or_else(|| missing("store folder", "dir", "dir"))?;
  let token_file = token_file
    .or(file.token_file)
    .ok_or_else(|| missing("token file", "token-file", "token_file"))?;
  Ok((listen, expanded(&dir)?, root, token_file, account))
}

/// The client a command reaches the service with, and the space it works in where the command names none.
fn reach(
  at: Reach,
  space: Option<String>,
  root_space: Option<String>,
  file: SettingsFile,
) -> Result<Reached, String> {
  let space_key = space.unwrap_or_else(|| root_key(root_space, &file));
  let address = match (at.address.filter(|address| !address.is_empty()), file.listen) {
    (Some(address), _) => address,
    (None, Some(listen)) => format!("http://{listen}"),
    (None, None) => {
      return Err(
        "No address is given: name one with --address, or as `listen` in the settings file.".to_owned(),
      );
    }
  };
  let token = match (
    at.token.map(|token| token.trim().to_owned()).filter(|token| !token.is_empty()),
    at.token_file.or(file.token_file),
  ) {
    (Some(token), _) => token,
    (None, Some(file)) => token_in(&file)?,
    (None, None) => {
      return Err(
        "No token is given: name one with --token or --token-file, or as `token_file` in the settings file."
          .to_owned(),
      );
    }
  };
  let client =
    Client::new(&address, token).map_err(|failure| format!("The address does not serve: {failure}."))?;

  Ok(Reached {
    space: space_key,
    client,
  })
}

/// The key a command works in where it names none: the one the command line gives, else the one the settings
/// give, else the store's own folder as it is named by default.
fn root_key(given: Option<String>, file: &SettingsFile) -> String {
  given
    .or_else(|| file.root_space.clone())
    .unwrap_or_else(|| DEFAULT_ROOT_SPACE.to_owned())
}

/// The service as one reading command reaches it, and the space that command works in.
struct Reached {
  client: Client,
  space: String,
}

/// Opens the folder, binds the port and serves until SIGTERM or SIGINT, then drains within the deadline.
async fn serve(
  listen: SocketAddr,
  folder: PathBuf,
  root_space: String,
  token_file: &Path,
  account: Option<Account>,
) -> Result<(), String> {
  if !listen.ip().is_loopback() {
    return Err(format!("The listen address {listen} is not on loopback."));
  }

  let signals = signals()?;
  let token = token_in(token_file)?;
  let store = Store::open(&folder).map_err(|why| format!("{why}."))?;
  let listener = TcpListener::bind(listen)
    .await
    .map_err(|error| format!("The address {listen} cannot be bound: {error}."))?;
  let service = Service::new(Arc::new(store), token, root_space).asking(account.clone());

  if let Some(account) = &account {
    account.declare_in_background();
  }

  match service::serve(listener, service, signals, DRAIN).await {
    Err(error) => Err(format!("The service stopped serving: {error}.")),
    Ok(Ended::Drained) => Ok(()),
    Ok(Ended::Cut) => {
      eprintln!("The drain was cut with calls still in flight.");
      Ok(())
    }
  }
}

/// Each SIGTERM or SIGINT as it comes: the first stops the service, the next cuts its drain. Both are caught
/// from the moment the stream is made, so a signal that comes while the service is still starting is not
/// lost.
fn signals() -> Result<impl Stream<Item = ()>, String> {
  let catch = |kind: SignalKind| {
    signal(kind).map_err(|error| format!("The stop's signals cannot be caught: {error}."))
  };
  let terminate = catch(SignalKind::terminate())?;
  let interrupt = catch(SignalKind::interrupt())?;

  Ok(futures_util::stream::unfold(
    (terminate, interrupt),
    |(mut terminate, mut interrupt)| async move {
      tokio::select! {
        Some(()) = terminate.recv() => {}
        Some(()) = interrupt.recv() => {}
        else => return None,
      }

      Some(((), (terminate, interrupt)))
    },
  ))
}

/// Asks the service's health; ready is the only success.
async fn health(at: Reach, root_space: Option<String>, file: SettingsFile) -> Result<(), String> {
  let reached = reach(at, None, root_space, file)?;

  match reached.client.health().await {
    Ok(health) => {
      println!("The service is ready, keeping {}.", health.dir);
      Ok(())
    }
    Err(failure) => Err(said(&failure)),
  }
}

/// Lists a space's secrets: the time each last changed, then its name. Never a value, never a key.
async fn list(at: At, root_space: Option<String>, file: SettingsFile) -> Result<(), String> {
  let At { reach: at, space } = at;
  let reached = reach(at, space, root_space, file)?;
  let listed = reached.client.list(&reached.space).await.map_err(|failure| said(&failure))?;

  for secret in listed.secrets {
    println!("{}  {}", shown(secret.changed_at), secret.name);
  }

  Ok(())
}

/// Writes one value under one name: the value asked of the terminal with nothing echoed, or taken from
/// standard input, and written ended by a single newline. What stands under the name is replaced and kept as
/// its previous value.
async fn put(at: At, root_space: Option<String>, file: SettingsFile, name: &str) -> Result<(), String> {
  let At { reach: at, space } = at;
  let reached = reach(at, space, root_space, file)?;
  let asked = terminal::line(&format!("value for {name} (hidden, Enter to finish): "))
    .map_err(|error| format!("The value could not be read: {error}."))?;
  let value = ended(asked.trim_end_matches(['\n', '\r']));

  if value.is_empty() {
    return Err("The value is empty: nothing was written.".to_owned());
  }

  let ask = SecretAsk {
    value,
    replace: true,
    encoding: SecretEncoding::Text,
    fields: false,
  };

  match reached.client.put(&reached.space, name, &ask).await {
    Ok((replaced, kept)) => {
      println!(
        "Wrote {name} in the space {} ({} bytes, mode 600, {}).",
        reached.space,
        kept.bytes,
        if replaced {
          format!("the value before kept as `{name}.previous`")
        } else {
          "made".to_owned()
        }
      );

      Ok(())
    }
    Err(failure) => Err(said(&failure)),
  }
}

/// Takes one secret away, leaving what stood under it as its previous value.
async fn remove(at: At, root_space: Option<String>, file: SettingsFile, name: &str) -> Result<(), String> {
  let At { reach: at, space } = at;
  let reached = reach(at, space, root_space, file)?;

  match reached.client.delete(&reached.space, name).await {
    Ok(()) => {
      println!(
        "Took {name} away from the space {}; its value stands as `{name}.previous`.",
        reached.space
      );

      Ok(())
    }
    Err(failure) => Err(said(&failure)),
  }
}

/// A value ended by one newline, which is how every reader that trims a value expects the file to read.
fn ended(value: &str) -> String {
  format!("{value}\n")
}

/// The moment a secret last changed, in the machine's own zone, as `ls` prints it.
fn shown(changed_at: i64) -> String {
  MachineZone
    .timestamp_millis_opt(changed_at)
    .single()
    .map_or_else(|| changed_at.to_string(), |at| at.format("%Y-%m-%d %H:%M").to_string())
}

/// What a call came to, in one sentence for the terminal. A refusal keeps the service's own sentence; a
/// transport failure says the service did not answer.
fn said(failure: &Failure) -> String {
  match failure {
    Failure::Refused { status, error, .. } => format!("The service refused {status}: {error}"),
    other => other.to_string(),
  }
}
