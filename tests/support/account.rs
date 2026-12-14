//! A stand-in for the account service: it keeps what a unit declares to it and answers each declaration with
//! the next status it was given, 200 once they are used up.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::put;
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::watch;

/// What a unit declared and what it declared it under.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
  pub key: String,
  pub bearer: String,
  pub lines: Vec<Value>,
}

struct Standing {
  answers: Mutex<VecDeque<u16>>,
  declared: watch::Sender<Vec<Declaration>>,
}

pub struct Account {
  pub address: String,
  standing: Arc<Standing>,
}

async fn declare(
  State(standing): State<Arc<Standing>>,
  headers: HeaderMap,
  Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
  let text =
    |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned();
  let declaration = Declaration {
    key: text("caller-key"),
    bearer: text("authorization"),
    lines: body["relations"].as_array().cloned().unwrap_or_default(),
  };
  standing.declared.send_modify(|declared| declared.push(declaration));
  let status = standing.answers.lock().expect("the answers").pop_front().unwrap_or(200);

  (StatusCode::from_u16(status).expect("a status"), Json(json!({})))
}

impl Account {
  /// The stand-in answering on a free loopback port.
  pub async fn stand(answers: &[u16]) -> Account {
    let standing = Arc::new(Standing {
      answers: Mutex::new(answers.iter().copied().collect()),
      declared: watch::channel(Vec::new()).0,
    });
    let router = Router::new().route("/relations/designed", put(declare)).with_state(standing.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
    let address = format!("http://{}", listener.local_addr().expect("the port the test got"));
    tokio::spawn(async move { axum::serve(listener, router).await });

    Account { address, standing }
  }

  /// Every declaration received, once there is one.
  pub async fn declared(&self) -> Vec<Declaration> {
    let mut told = self.standing.declared.subscribe();
    let declared = told.wait_for(|declared| !declared.is_empty()).await.expect("the stand-in stands");

    declared.clone()
  }
}
