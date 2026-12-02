//! The routes (docs/api.md, 「Routes」): the token every one of them takes, the space a call reaches, the
//! answers and the codes, and that no answer of any kind carries a value.

use std::fs;

use secret_store::wire::{SecretAsk, SecretEncoding};

use crate::support::{ROOT_SPACE, TOKEN, standing};

fn ask(value: &str) -> SecretAsk {
  SecretAsk {
    value: value.to_owned(),
    replace: false,
    encoding: SecretEncoding::Text,
    fields: false,
  }
}

#[tokio::test]
async fn every_route_takes_the_bearer_token() {
  let standing = standing().await;
  let wrong =
    secret_store::client::Client::new(&standing.base, "another-token").expect("the address reads");

  let refused = [
    wrong.health().await.map(drop),
    wrong.list(ROOT_SPACE).await.map(drop),
    wrong.space(ROOT_SPACE).await.map(drop),
    wrong.put(ROOT_SPACE, "card.token", &ask("v\n")).await.map(drop),
    wrong.delete(ROOT_SPACE, "card.token").await,
    wrong.remove_space("users/7").await.map(drop),
  ];

  for failure in refused {
    match failure {
      Err(failure) => {
        assert_eq!(failure.status(), 401);
        assert_eq!(failure.code(), "unauthorized");
      }
      ok => panic!("the call answered {ok:?} where a refusal was asked"),
    }
  }
}

#[tokio::test]
async fn health_says_the_service_stands_and_names_its_folder() {
  let standing = standing().await;
  let health = standing.client().await.health().await.expect("the service answers");

  assert!(health.ready);
  assert_eq!(health.dir, standing.dir.display().to_string());
}

#[tokio::test]
async fn a_write_answers_made_then_replaced_and_its_name_size_and_time_only() {
  let standing = standing().await;
  let client = standing.client().await;
  let (replaced, made) =
    client.put(ROOT_SPACE, "card.token", &ask("first\n")).await.expect("the first write");

  assert!(!replaced);
  assert_eq!(made.name, "card.token");
  assert_eq!(made.bytes, 6);
  assert!(made.changed_at > 0);

  let one = standing.path(ROOT_SPACE, "card.token");
  let before = fs::read_to_string(&one).expect("the file reads");
  let (replaced, again) = client
    .put(
      ROOT_SPACE,
      "card.token",
      &SecretAsk {
        replace: true,
        ..ask("second-longer\n")
      },
    )
    .await
    .expect("the second write replaces");

  assert!(replaced);
  assert_eq!(again.bytes, 14);
  assert_eq!(fs::read_to_string(&one).expect("the file holds the new value"), "second-longer\n");
  assert_eq!(before, "first\n");
}

#[tokio::test]
async fn no_answer_and_no_refusal_carries_a_value() {
  let standing = standing().await;
  let client = standing.client().await;
  let value = "a-value-nobody-may-see";
  let bytes = [0xff_u8, 0xfe, 0x00];

  client.put(ROOT_SPACE, "card.token", &ask(value)).await.expect("the write goes");
  let listed = client.list(ROOT_SPACE).await.expect("the list answers");

  assert!(!format!("{listed:?}").contains(value), "a list carried a value");
  assert!(
    fs::read_to_string(standing.path(ROOT_SPACE, "card.token"))
      .expect("the file reads")
      .contains(value)
  );

  // A `fields` write over bytes that are not text is refused for what they are, and says nothing of the
  // value that came.
  use base64::Engine;
  client
    .put(
      ROOT_SPACE,
      "raw.bin",
      &SecretAsk {
        value: base64::engine::general_purpose::STANDARD.encode(bytes),
        encoding: SecretEncoding::Base64,
        ..ask("")
      },
    )
    .await
    .expect("the bytes are written");

  let refused = client
    .put(
      ROOT_SPACE,
      "raw.bin",
      &SecretAsk {
        value: value.to_owned(),
        fields: true,
        ..ask("")
      },
    )
    .await
    .expect_err("no fields lay over bytes that are not text");
  let said = refused.to_string();

  assert_eq!(refused.code(), "not-text");
  assert!(!said.contains(value), "a refusal carried a value: {said}");
}

#[tokio::test]
async fn a_name_that_stands_is_refused_till_the_call_says_replace() {
  let standing = standing().await;
  let client = standing.client().await;
  client.put(ROOT_SPACE, "card.token", &ask("first\n")).await.expect("the write goes");

  let refused = client
    .put(ROOT_SPACE, "card.token", &ask("second\n"))
    .await
    .expect_err("the name stands");

  assert_eq!(refused.status(), 409);
  assert_eq!(refused.code(), "secret-exists");
}

#[tokio::test]
async fn a_base64_value_is_written_as_its_bytes_and_a_bad_one_is_refused() {
  let standing = standing().await;
  let client = standing.client().await;
  let bytes = [0u8, 1, 2, 255];

  use base64::Engine;
  client
    .put(
      "users/7",
      "bytes.bin",
      &SecretAsk {
        value: base64::engine::general_purpose::STANDARD.encode(bytes),
        encoding: SecretEncoding::Base64,
        ..ask("")
      },
    )
    .await
    .expect("the bytes are written");

  assert_eq!(fs::read(standing.path("users/7", "bytes.bin")).expect("the file reads"), bytes);

  let refused = client
    .put(
      ROOT_SPACE,
      "card.token",
      &SecretAsk {
        value: "!!!".to_owned(),
        encoding: SecretEncoding::Base64,
        ..ask("")
      },
    )
    .await
    .expect_err("the value does not decode");

  assert_eq!(refused.code(), "bad-value");
}

#[tokio::test]
async fn each_space_is_its_own_folder_and_a_key_reaches_it_in_one_segment() {
  let standing = standing().await;
  let client = standing.client().await;

  client
    .put(ROOT_SPACE, "card.token", &ask("platform\n"))
    .await
    .expect("the platform's write goes");
  client
    .put("users/7", "card.token", &ask("person\n"))
    .await
    .expect("a person's write goes");
  client.put("units/3", "card.token", &ask("unit\n")).await.expect("a unit's write goes");

  for (space, value) in [(ROOT_SPACE, "platform\n"), ("users/7", "person\n"), ("units/3", "unit\n")] {
    assert_eq!(fs::read_to_string(standing.path(space, "card.token")).expect("the file reads"), value);
    assert_eq!(client.list(space).await.expect("the list answers").secrets.len(), 1);
  }

  assert!(client.list("users/8").await.expect("a space never written is empty").secrets.is_empty());
  assert_eq!(client.space("users/9").await.expect("a space never written answers").files, 0);
}

#[tokio::test]
async fn a_key_that_names_no_space_is_refused_as_is_a_name() {
  let standing = standing().await;
  let client = standing.client().await;

  for key in ["../elsewhere", "a/../b", ".hidden", "a/b/c/d/e", "users/7.previous"] {
    assert_eq!(
      client.list(key).await.expect_err("no such space").code(),
      "bad-space",
      "the key {key:?}"
    );
  }

  let refused = client.put(ROOT_SPACE, "bad name", &ask("v\n")).await.expect_err("no such name");
  assert_eq!(refused.code(), "bad-name");
  assert!(!refused.to_string().contains("bad name"), "the refusal repeated the name");
}

#[tokio::test]
async fn a_secret_removed_is_answered_gone_and_its_value_kept() {
  let standing = standing().await;
  let client = standing.client().await;
  client.put("users/7", "card.token", &ask("first\n")).await.expect("the write goes");

  client.delete("users/7", "card.token").await.expect("the removal goes");
  assert!(!standing.path("users/7", "card.token").exists());
  assert_eq!(
    fs::read_to_string(standing.path("users/7", "card.token.previous")).expect("the keeper reads"),
    "first\n"
  );

  assert_eq!(
    client.delete("users/7", "card.token").await.expect_err("nothing stands").code(),
    "not-found"
  );
}

#[tokio::test]
async fn a_space_is_removed_whole_and_the_store_own_folder_is_never() {
  let standing = standing().await;
  let client = standing.client().await;
  client.put("users/7", "card.token", &ask("first\n")).await.expect("the write goes");

  assert_eq!(client.space("users/7").await.expect("the space answers").files, 1);
  assert_eq!(client.remove_space("users/7").await.expect("the space is removed").files, 1);
  assert!(!standing.path("users/7", "card.token").exists());

  let refused = client.remove_space(ROOT_SPACE).await.expect_err("the deployment's own folder stays");
  assert_eq!(refused.status(), 403);
  assert_eq!(refused.code(), "root-space");
}

#[tokio::test]
async fn a_body_that_does_not_read_is_refused_without_repeating_itself() {
  let standing = standing().await;
  let answer = reqwest::Client::new()
    .put(format!("{}/spaces/root/secrets/card.token", standing.base))
    .header(reqwest::header::AUTHORIZATION, format!("Bearer {TOKEN}"))
    .header(reqwest::header::CONTENT_TYPE, "application/json")
    .body(r#"{"value":"a-word-nobody-repeats","other":1}"#)
    .send()
    .await
    .expect("the call goes out");

  assert_eq!(answer.status(), 400);
  let body = answer.text().await.expect("the refusal reads");
  assert!(body.contains("bad-request"), "the refusal says its code: {body}");
  assert!(!body.contains("a-word-nobody-repeats"), "the refusal repeated the body: {body}");
}
