//! The serving loop (docs/api.md, 「The service」): it answers on the address configured, closes the port on
//! the signal and drains what is in flight.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{StreamExt as _, stream};
use secret_store::routes::Service;
use secret_store::service::{self, Ended};
use secret_store::store::Store;
use tokio::net::TcpListener;

use crate::support::{ROOT_SPACE, TOKEN};

#[tokio::test]
async fn the_service_answers_then_closes_its_port_and_drains() {
  let folder = tempfile::tempdir().expect("a test folder is made");
  let store = Arc::new(Store::open(folder.path()).expect("the store opens"));
  let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await.expect("a port is free");
  let port = listener.local_addr().expect("the port the test got").port();
  let service = Service::new(store.clone(), TOKEN, ROOT_SPACE);

  // The signal is the sender's end going away, so the stop begins exactly when the test lets go of it.
  let (held, released) = tokio::sync::oneshot::channel::<()>();
  let signals = stream::once(async move { released.await.ok() }).map(|_| ());
  let served = tokio::spawn(service::serve(listener, service, signals, Duration::from_secs(5)));

  let client = secret_store::client::Client::new(&format!("http://127.0.0.1:{port}"), TOKEN)
    .expect("the address reads");
  client
    .put(
      ROOT_SPACE,
      "card.token",
      &secret_store::wire::SecretAsk {
        value: "first\n".to_owned(),
        replace: false,
        encoding: secret_store::wire::SecretEncoding::Text,
        fields: false,
      },
    )
    .await
    .expect("a call is answered while the service stands");
  assert_eq!(fs_bytes(&folder.path().join("card.token")), b"first\n");

  drop(held);
  let ended = served.await.expect("the serving loop ends").expect("it ends without an io failure");

  assert_eq!(ended, Ended::Drained);
  assert!(
    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await.is_ok(),
    "the port stands open again once the service drained"
  );
  // What the call left behind stays where it was written.
  assert_eq!(fs_bytes(&folder.path().join("card.token")), b"first\n");
}

fn fs_bytes(path: &std::path::Path) -> Vec<u8> {
  std::fs::read(path).expect("the file reads")
}
