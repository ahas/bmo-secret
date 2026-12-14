//! A stand-in for the account service: it keeps what a unit declares to it and answers each declaration with
//! the next status it was given, 200 once they are used up; and it answers who a key belongs to and whether
//! that unit holds what is asked, read off the lines declared.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{post, put};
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
  keys: HashMap<String, String>,
  checks: Mutex<Vec<Value>>,
}

fn rank(relation: &str) -> u8 {
  match relation {
    "owner" | "admin" => 3,
    "editor" => 2,
    "viewer" => 1,
    _ => 0,
  }
}

async fn check(
  State(standing): State<Arc<Standing>>,
  headers: HeaderMap,
  Json(body): Json<Value>,
) -> Json<Value> {
  let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
  let mut asked = body.clone();
  asked["askedUnder"] = json!(header("caller-key"));
  asked["askedWith"] = json!(header("authorization"));
  standing.checks.lock().expect("the checks").push(asked);
  let text = |name: &str| body[name].as_str().unwrap_or_default();
  let Some(caller) = standing.keys.get(text("key")) else {
    return Json(json!({ "caller": null, "holds": false }));
  };
  let kind = text("object").rsplit_once(':').map(|(kind, _)| format!("{kind}:*")).unwrap_or_default();
  let holds = standing.declared.borrow().iter().flat_map(|declared| &declared.lines).any(|line| {
    line["subject"] == format!("service:{caller}")
      && rank(line["relation"].as_str().unwrap_or_default()) >= rank(text("relation"))
      && (line["object"] == text("object") || line["object"] == kind.as_str())
  });

  Json(json!({ "caller": caller, "holds": holds }))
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
    Account::knowing(answers, &[]).await
  }

  /// The same stand-in knowing each key as the unit it is given with.
  pub async fn knowing(answers: &[u16], keys: &[(&str, &str)]) -> Account {
    let standing = Arc::new(Standing {
      answers: Mutex::new(answers.iter().copied().collect()),
      declared: watch::channel(Vec::new()).0,
      keys: keys.iter().map(|(key, unit)| ((*key).to_owned(), (*unit).to_owned())).collect(),
      checks: Mutex::default(),
    });
    let router = Router::new()
      .route("/relations/designed", put(declare))
      .route("/callers/check", post(check))
      .with_state(standing.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
    let address = format!("http://{}", listener.local_addr().expect("the port the test got"));
    tokio::spawn(async move { axum::serve(listener, router).await });

    Account { address, standing }
  }

  /// Every question asked of who a key belongs to, in order.
  pub fn checks(&self) -> Vec<Value> {
    self.standing.checks.lock().expect("the checks").clone()
  }

  /// Every declaration received, once there is one.
  pub async fn declared(&self) -> Vec<Declaration> {
    let mut told = self.standing.declared.subscribe();
    let declared = told.wait_for(|declared| !declared.is_empty()).await.expect("the stand-in stands");

    declared.clone()
  }
}
