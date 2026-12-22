//! The store (docs/store.md): what a write leaves behind, what a list reads of a file, what the removals
//! take, and the rules a name and a space follow. Every case works on a folder of its own.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Barrier};

use secret_store::space::Space;
use secret_store::store::{Store, Written};

const ROOT: &str = "root";

struct Kept {
  store: Arc<Store>,
  folder: tempfile::TempDir,
}

fn store() -> Kept {
  let folder = tempfile::tempdir().expect("a test folder is made");
  let store = Arc::new(Store::open(folder.path()).expect("the store opens"));

  Kept { store, folder }
}

fn space(store: &Store, key: &str) -> Space {
  Space::read(key, ROOT, store.folder()).expect("the key names a space")
}

/// One file of the shape test: the name it stands under, the bytes it holds, and the line keys a list answers
/// for it, where it answers any.
type Case = (&'static str, &'static [u8], Option<&'static [&'static str]>);

fn mode(path: &Path) -> u32 {
  fs::symlink_metadata(path).expect("the entry stands").permissions().mode() & 0o777
}

#[test]
fn a_write_makes_the_file_lists_it_and_keeps_it_private() {
  let held = store();
  let space = space(&held.store, ROOT);
  let (kept, written) = held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");

  assert_eq!(written, Written::Made);
  assert_eq!(kept.name, "card.token");
  assert_eq!(kept.bytes, 6);
  assert_eq!(fs::read(held.folder.path().join("card.token")).expect("the file reads"), b"first\n");
  assert_eq!(mode(&held.folder.path().join("card.token")), 0o600);

  let listed = held.store.list(&space).expect("the space lists");
  assert_eq!(listed.len(), 1);
  assert_eq!(listed[0].name, "card.token");
  assert!(listed[0].changed_at > 0);
}

#[test]
fn a_replaced_value_is_kept_as_the_previous_one_and_never_listed() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the first write goes");
  let (_, written) =
    held.store.put(&space, "card.token", b"second\n", true).expect("the second write goes");

  assert_eq!(written, Written::Replaced);
  assert_eq!(fs::read(held.folder.path().join("card.token")).expect("the file reads"), b"second\n");
  assert_eq!(
    fs::read(held.folder.path().join("card.token.previous")).expect("the keeper reads"),
    b"first\n"
  );
  assert_eq!(mode(&held.folder.path().join("card.token.previous")), 0o600);

  let listed = held.store.list(&space).expect("the space lists");
  assert_eq!(listed.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["card.token"]);
}

#[test]
fn a_name_that_stands_is_refused_until_the_call_says_replace() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the first write goes");
  let refusal = held
    .store
    .put(&space, "card.token", b"second\n", false)
    .expect_err("the stand-off refuses");

  assert_eq!(refusal.code, "secret-exists");
  assert_eq!(
    fs::read(held.folder.path().join("card.token")).expect("the file stands as it was"),
    b"first\n"
  );
}

#[test]
fn an_empty_value_is_refused_so_no_write_empties_a_name() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");

  let refusal = held.store.put(&space, "card.token", b"", true).expect_err("the empty value refuses");
  assert_eq!(refusal.code, "empty-value");
  assert_eq!(fs::read(held.folder.path().join("card.token")).expect("the file stands"), b"first\n");
}

#[test]
fn a_name_the_store_does_not_take_is_refused_without_repeating_it() {
  let held = store();
  let space = space(&held.store, "users/7");

  for name in ["", ".hidden", "a/b", "x.previous", "..", "with space", &"n".repeat(201)] {
    let refusal = held
      .store
      .put(&space, name, b"v\n", false)
      .expect_err("the name is none the store takes");

    assert_eq!(refusal.code, "bad-name", "the name {name:?}");
    assert!(
      !refusal.detail.contains(name) || name.is_empty(),
      "the refusal repeats the name: {refusal:?}"
    );
  }
}

#[test]
fn a_folder_in_the_space_is_no_secret_name_and_is_never_listed() {
  let held = store();
  let space = space(&held.store, ROOT);
  fs::create_dir(held.folder.path().join("users")).expect("a folder stands");

  let refusal = held.store.put(&space, "users", b"v\n", false).expect_err("a folder is no name");
  assert_eq!(refusal.code, "name-is-a-folder");
  let refusal = held.store.put_fields(&space, "users", b"A=1\n").expect_err("nor for a write of fields");
  assert_eq!(refusal.code, "name-is-a-folder");

  held
    .store
    .put(&space, "card.token", b"first\n", false)
    .expect("another name still writes");
  let listed = held.store.list(&space).expect("the space lists");
  assert_eq!(listed.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["card.token"]);
}

#[test]
fn a_space_folder_is_made_private_at_the_first_write() {
  let held = store();
  let space = space(&held.store, "users/7");

  assert!(!held.folder.path().join("users/7").exists());
  held
    .store
    .put(&space, "card.token", b"first\n", false)
    .expect("the write makes the folder");
  assert_eq!(
    fs::read(held.folder.path().join("users/7/card.token")).expect("the file reads"),
    b"first\n"
  );
  assert_eq!(mode(&held.folder.path().join("users/7")), 0o700);
}

#[test]
fn the_keys_of_a_file_are_read_only_where_the_file_is_all_lines_of_them() {
  let held = store();
  let space = space(&held.store, ROOT);

  let cases: [Case; 8] = [
    ("fields", b"API_KEY=1\nBASE=x\n", Some(&["API_KEY", "BASE"])),
    ("a_repeat_of_a_key", b"A=1\nB=2\nA=3\n", Some(&["A", "B", "A"])),
    ("one_line", b"API_KEY=1\n", Some(&["API_KEY"])),
    ("no_final_newline", b"API_KEY=1", Some(&["API_KEY"])),
    ("a_bare_value", b"solo-token\n", None),
    ("a_blank_line_among_them", b"A=1\n\nB=2\n", None),
    ("not_text", &[0xff_u8, 0xfe, 0x00, 0x01], None),
    ("too_large_for_a_form", &[b'A'; 16 * 1024 + 1], None),
  ];

  for (name, value, _) in cases {
    held.store.put(&space, name, value, false).expect("the write goes");
  }

  let listed = held.store.list(&space).expect("the space lists");

  for (name, _, keys) in cases {
    let row = listed.iter().find(|row| row.name == name).expect("the secret is listed");

    assert_eq!(
      row.keys.as_deref().map(<[String]>::to_vec),
      keys.map(|keys| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<String>>()),
      "the file of {name}"
    );
  }
}

#[test]
fn lines_are_laid_over_the_standing_ones_and_a_new_field_is_added_after_them() {
  let held = store();
  let space = space(&held.store, ROOT);
  held
    .store
    .put(&space, "login", b"USERNAME=a\nPASSWORD=old\nHOST=h\n", false)
    .expect("the write goes");

  let (_, written) = held
    .store
    .put_fields(&space, "login", b"PASSWORD=new\nEXTRA=e\n")
    .expect("the lines lay over");

  assert_eq!(written, Written::Replaced);
  assert_eq!(
    fs::read_to_string(held.folder.path().join("login")).expect("the file reads"),
    "USERNAME=a\nPASSWORD=new\nHOST=h\nEXTRA=e\n"
  );

  let (_, written) = held
    .store
    .put_fields(&space, "fresh", b"A=1\n")
    .expect("a name that holds nothing takes the lines");
  assert_eq!(written, Written::Made);
  assert_eq!(fs::read_to_string(held.folder.path().join("fresh")).expect("the file reads"), "A=1\n");
}

#[test]
fn fields_written_to_one_name_at_once_all_stand() {
  let held = store();
  let space = space(&held.store, ROOT);
  let fields: Vec<String> = (0..8).map(|one| format!("FIELD_{one}=v")).collect();
  let start = Barrier::new(fields.len());

  std::thread::scope(|scope| {
    for field in &fields {
      scope.spawn(|| {
        start.wait();
        held.store.put_fields(&space, "login", field.as_bytes()).expect("the lines lay over");
      });
    }
  });

  let written = fs::read_to_string(held.folder.path().join("login")).expect("the file reads");
  let mut stood: Vec<&str> = written.lines().collect();
  stood.sort_unstable();
  assert_eq!(stood, fields);
}

#[test]
fn a_removal_leaves_the_value_as_its_previous_and_a_second_is_absent() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");
  held.store.remove(&space, "card.token").expect("the removal goes");

  assert!(!held.folder.path().join("card.token").exists());
  assert_eq!(
    fs::read(held.folder.path().join("card.token.previous")).expect("the keeper reads"),
    b"first\n"
  );

  let refusal = held.store.remove(&space, "card.token").expect_err("nothing stands now");
  assert_eq!(refusal.code, "not-found");
}

#[test]
fn a_space_counts_every_file_under_it_and_is_removed_whole() {
  let held = store();
  let space = space(&held.store, "users/7");
  held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");
  fs::create_dir_all(held.folder.path().join("users/7/deeper")).expect("a folder under the space stands");
  fs::write(held.folder.path().join("users/7/deeper/inner"), b"v\n").expect("a file under it stands");

  assert_eq!(held.store.files_in(&space).expect("the space counts"), 2);
  assert_eq!(held.store.remove_space(&space).expect("the space is removed"), 2);
  assert!(!held.folder.path().join("users/7").exists());
  assert_eq!(held.store.files_in(&space).expect("a space that never stood counts none"), 0);
  assert_eq!(held.store.remove_space(&space).expect("a space gone is removed already"), 0);
}

#[test]
fn the_store_own_folder_is_never_removed() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");

  let refusal = held.store.remove_space(&space).expect_err("the store's own folder stays");
  assert_eq!(refusal.code, "root-space");
  assert!(held.folder.path().join("card.token").exists());
}

#[test]
fn a_link_and_a_folder_are_passed_over_by_the_list_and_counted_as_they_are() {
  let held = store();
  let space = space(&held.store, ROOT);
  held.store.put(&space, "card.token", b"first\n", false).expect("the write goes");
  std::os::unix::fs::symlink(held.folder.path().join("card.token"), held.folder.path().join("link.name"))
    .expect("a link stands");

  let listed = held.store.list(&space).expect("the space lists");
  assert_eq!(listed.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["card.token"]);
  assert_eq!(held.store.files_in(&space).expect("the count takes the folder as it stands"), 2);
}
