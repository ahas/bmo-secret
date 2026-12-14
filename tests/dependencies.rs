//! The dependencies: crates from the registry, and among other repositories only the base's transport crate,
//! whose road reaches a service standing on this machine by its socket, and its client of the account
//! service. Nothing by git, nothing else by path, and no dependency on another unit.

use std::path::Path;

use crate::support;

use support::{ROOT, manifest};
use toml::Value;

/// The crates taken from another repository, each with where its manifest stands.
const BASE: [(&str, &str); 2] = [
  ("bmo-app-transport", "../../base/app-sdk/crates/transport"),
  ("bmo-chain", "../../base/chat/chain"),
];

/// Every dependency table the manifest holds, by name.
fn tables(manifest: &toml::Table) -> Vec<(&str, &toml::Table)> {
  ["dependencies", "dev-dependencies", "build-dependencies"]
    .into_iter()
    .filter_map(|name| manifest.get(name).and_then(Value::as_table).map(|table| (name, table)))
    .collect()
}

#[test]
fn the_only_things_reaching_out_of_the_repository_are_the_base_libraries() {
  let read = manifest(&Path::new(ROOT).join("Cargo.toml"));
  let mut reached = vec![];

  for (table, entries) in tables(&read) {
    for (name, given) in entries {
      let Value::Table(one) = given else {
        continue;
      };

      if let Some(path) = one.get("path").and_then(Value::as_str) {
        reached.push((table, name.as_str(), path));
      }

      for key in ["git", "rev", "branch", "tag"] {
        assert!(
          !one.contains_key(key),
          "the dependency {name} of {table} is taken from a git repository, which nothing here may be"
        );
      }
    }
  }

  reached.sort_unstable();
  assert_eq!(
    reached,
    BASE.map(|(name, path)| ("dependencies", name, path)),
    "the repository reaches out only to the base libraries"
  );
}

#[test]
fn the_crates_taken_are_the_base_libraries_the_declaration_allows() {
  for (name, path) in BASE {
    // The path leads to the base checkout beside this one, to a package named for the base library.
    let there = Path::new(ROOT).join(path).join("Cargo.toml");

    if there.is_file() {
      let package = manifest(&there)
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(Value::as_str)
        .expect("the crate names its package")
        .to_owned();

      assert_eq!(package, name, "the path leads to another package than the base library named");
    }
  }

  let declaration = manifest(&Path::new(ROOT).join("testbed.toml"));
  let allowed: Vec<&str> = declaration
    .get("check")
    .and_then(|check| check.get("base_libraries"))
    .and_then(Value::as_array)
    .expect("the declaration names the base libraries")
    .iter()
    .map(|one| one.as_str().expect("a base library is a name"))
    .collect();

  assert_eq!(
    allowed,
    BASE.map(|(name, _)| name),
    "the declaration allows the base libraries that are taken"
  );
}
