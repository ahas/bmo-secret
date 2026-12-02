//! The space keys (docs/store.md, 「The space keys」): a key is a path under the store's folder, the root key
//! is the folder itself, and nothing a key can name reaches outside it.

use std::path::Path;

use secret_store::space::Space;

const STORE: &str = "/store";

fn read(key: &str) -> Result<Space, ()> {
  Space::read(key, "root", Path::new(STORE)).map_err(|_| ())
}

#[test]
fn the_root_key_is_the_store_own_folder() {
  let root = read("root").expect("the root key names a space");

  assert!(root.is_root);
  assert_eq!(root.folder, Path::new(STORE));
  assert_eq!(root.key, "root");
}

#[test]
fn every_other_key_is_a_folder_under_the_store() {
  let person = read("users/7").expect("a person's key names a space");

  assert!(!person.is_root);
  assert_eq!(person.folder, Path::new("/store/users/7"));

  assert_eq!(read("units/3").expect("a unit's key").folder, Path::new("/store/units/3"));
  assert_eq!(
    read("team-1.east").expect("a folder of one segment").folder,
    Path::new("/store/team-1.east")
  );
}

#[test]
fn a_key_that_could_lead_out_of_the_store_names_no_space() {
  for key in [
    "",
    "/",
    "..",
    ".",
    "../elsewhere",
    "users/../secrets",
    "users//7",
    "users/7/",
    "/users/7",
    ".hidden",
    "users/.ssh",
    "users/7.previous",
    "users/7/8/9/10",
    "users/7 8",
    "users/%2F..",
    &("a".repeat(201)),
    &("a".repeat(65)),
  ] {
    assert!(read(key).is_err(), "the key {key:?} is none the store takes");
  }
}

#[test]
fn a_root_key_of_the_deployments_own_names_the_store_too() {
  let space = Space::read("owner", "owner", Path::new("/store")).expect("the deployment's own root key");

  assert!(space.is_root);
  assert_eq!(space.folder, Path::new("/store"));
  assert!(!Space::read("root", "owner", Path::new("/store")).expect("another key").is_root);
}
