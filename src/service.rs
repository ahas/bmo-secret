//! The service (docs/api.md, 「The service」): the routes served until the stop's signal, then a drain that
//! takes nothing new and waits for the calls in flight, up to the deadline or a second signal.

use std::io;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use tokio::net::TcpListener;

use crate::routes::{Service, router};

/// How a stop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
  /// Every call in flight was answered within the deadline.
  Drained,
  /// The deadline ran out, or a second signal came, with calls still in flight, which the exit cuts.
  Cut,
}

/// Serves the routes on `listener` until the first of `signals` comes or serving fails; then begins the
/// stop, so the port closes and nothing new is taken, and waits for the calls in flight to be answered, up
/// to `drain` or the next of `signals`, whichever comes first. A signal that ends leaves the drain to its
/// deadline.
pub async fn serve(
  listener: TcpListener,
  service: Service,
  signals: impl Stream<Item = ()>,
  drain: Duration,
) -> io::Result<Ended> {
  let stop = service.stop();
  let served = async {
    // Both roads answer this router: the address configured, and the machine's socket beside its port.
    let ended = bmo_app_transport::serving(listener, router(service))
      .with_graceful_shutdown(stop.begun())
      .await;
    // Serving that ends of itself stops the rest too, so the drain below still ends.
    stop.begin();
    ended
  };
  tokio::pin!(served);
  let mut signals = std::pin::pin!(signals);

  tokio::select! {
    ended = &mut served => return ended.map(|()| Ended::Drained),
    Some(()) = signals.next() => {}
  }
  stop.begin();
  eprintln!(
    "The service is stopping: it takes nothing new and waits up to {} seconds for the calls in flight.",
    drain.as_secs_f64()
  );

  tokio::select! {
    ended = tokio::time::timeout(drain, served) => match ended {
      Ok(ended) => ended.map(|()| Ended::Drained),
      Err(_) => Ok(Ended::Cut),
    },
    Some(()) = signals.next() => Ok(Ended::Cut),
  }
}
