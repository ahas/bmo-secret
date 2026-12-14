//! What the tests share: the root, the walk over the files the repository checks read, and a store standing
//! on loopback behind a token of the test's own, on a folder of its own that no real deployment keeps.

pub mod account;

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use secret_store::admission::Account;
use secret_store::routes::Service;
use secret_store::service;
use secret_store::store::Store;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// A manifest, read.
pub fn manifest(path: &Path) -> toml::Table {
  let text =
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{} is unreadable: {error}", shown(path)));
  text.parse().unwrap_or_else(|error| panic!("{} does not read: {error}", shown(path)))
}

/// Directories no check reads: build output and git's own.
const SKIPPED: [&str; 2] = ["target", ".git"];

pub fn is_skipped(name: &str) -> bool {
  SKIPPED.contains(&name)
}

/// Every file under `dir`, at any depth, skipping build output and git's directory. A directory that does
/// not exist holds no files.
pub fn files_under(dir: &Path) -> Vec<PathBuf> {
  let mut files = Vec::new();

  if dir.is_dir() {
    collect(dir, &mut files);
  }

  files.sort();
  files
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
  for entry in fs::read_dir(dir).expect("a directory is readable") {
    let entry = entry.expect("an entry is readable");
    let kind = entry.file_type().expect("an entry's type is readable");

    if kind.is_dir() {
      if !is_skipped(&entry.file_name().to_string_lossy()) {
        collect(&entry.path(), files);
      }
    } else if kind.is_file() {
      files.push(entry.path());
    }
  }
}

/// A path as it reads relative to the root, for a failure's message.
pub fn shown(path: &Path) -> String {
  path.strip_prefix(ROOT).unwrap_or(path).display().to_string()
}

/// The token every test's service takes. It is a test's own word, not a credential of anywhere.
pub const TOKEN: &str = "test-token";

/// The key every test's service names its own folder by.
pub const ROOT_SPACE: &str = "root";

/// A store standing on loopback, on a folder of the test's own.
pub struct Standing {
  /// The address to reach it at, with `http://` and no trailing slash.
  pub base: String,
  /// The folder it keeps, which the test reads to see what stands there.
  pub dir: PathBuf,
  served: JoinHandle<()>,
  /// Taken away with the standing store, so its folder outlives every call made to it.
  _folder: tempfile::TempDir,
}

impl Standing {
  /// The client the test calls it with.
  pub async fn client(&self) -> secret_store::client::Client {
    secret_store::client::Client::new(&self.base, TOKEN).expect("the address reads")
  }

  /// The path of one secret of the space the key names, as the store keeps it.
  pub fn path(&self, space: &str, name: &str) -> PathBuf {
    if space == ROOT_SPACE {
      return self.dir.join(name);
    }

    self.dir.join(space).join(name)
  }
}

impl Drop for Standing {
  fn drop(&mut self) {
    self.served.abort();
  }
}

/// The store standing on its own loopback port, serving until the returned guard is dropped. The folder is
/// made empty for the test and taken away with it.
pub async fn standing() -> Standing {
  standing_asking(None).await
}

/// The same store taking a unit's key too, asked of `account`.
pub async fn standing_asking(account: Option<Account>) -> Standing {
  let folder = tempfile::tempdir().expect("a test folder is made");
  let store = Arc::new(Store::at(folder.path().to_path_buf()));
  let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
    .await
    .expect("a loopback port is free");
  let port = listener.local_addr().expect("the port the test got").port();
  let service = Service::new(store, TOKEN, ROOT_SPACE).asking(account);
  let served = tokio::spawn(async move {
    let never = futures_util::stream::pending::<()>();
    let _ = service::serve(listener, service, never, Duration::from_secs(1)).await;
  });

  Standing {
    base: format!("http://127.0.0.1:{port}"),
    dir: folder.path().to_path_buf(),
    served,
    _folder: folder,
  }
}
