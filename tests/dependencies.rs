//! The dependencies: crates from the registry, and among other repositories only the base's transport crate,
//! whose road reaches a service standing on this machine by its socket. Nothing by git, nothing else by path,
//! and no dependency on another unit.

use std::path::Path;

use crate::support;

use support::{ROOT, manifest};
use toml::Value;

/// The one crate taken from another repository, and where its manifest stands.
const TRANSPORT: (&str, &str, &str) =
  ("bmo-app-transport", "../../base/app-sdk/crates/transport", "bmo-app-transport");

/// Every dependency table the manifest holds, by name.
fn tables(manifest: &toml::Table) -> Vec<(&str, &toml::Table)> {
  ["dependencies", "dev-dependencies", "build-dependencies"]
    .into_iter()
    .filter_map(|name| manifest.get(name).and_then(Value::as_table).map(|table| (name, table)))
    .collect()
}

#[test]
fn the_only_thing_reaching_out_of_the_repository_is_the_bases_transport() {
  let read = manifest(&Path::new(ROOT).join("Cargo.toml"));
  let mut reached = vec![];

  for (table, entries) in tables(&read) {
    for (name, given) in entries {
      let Value::Table(one) = given else {
        continue;
      };

      if let Some(path) = one.get("path").and_then(Value::as_str) {
        reached.push((table.to_owned(), name.to_owned(), path.to_owned()));
      }

      for key in ["git", "rev", "branch", "tag"] {
        assert!(
          !one.contains_key(key),
          "the dependency {name} of {table} is taken from a git repository, which nothing here may be"
        );
      }
    }
  }

  assert_eq!(
    reached,
    vec![("dependencies".to_owned(), TRANSPORT.0.to_owned(), TRANSPORT.1.to_owned())],
    "the repository reaches out only to the base's transport crate"
  );
}

#[test]
fn the_transport_crate_is_the_base_library_the_declaration_allows() {
  let (name, path, _) = TRANSPORT;
  let taken = manifest(&Path::new(ROOT).join("Cargo.toml"))
    .get("dependencies")
    .and_then(Value::as_table)
    .and_then(|entries| entries.get(name))
    .and_then(Value::as_table)
    .expect("the manifest names the transport crate")
    .get("path")
    .and_then(Value::as_str)
    .expect("it is taken by path")
    .to_owned();

  // The path leads to the base checkout beside this one, to a package named for the base library.
  let there = Path::new(ROOT).join(&taken).join("Cargo.toml");
  assert_eq!(taken, path);
  if there.is_file() {
    let package = manifest(&there)
      .get("package")
      .and_then(Value::as_table)
      .and_then(|package| package.get("name"))
      .and_then(Value::as_str)
      .expect("the crate names its package")
      .to_owned();

    assert_eq!(package, TRANSPORT.2, "the path leads to another package than the base library named");
  }

  let declaration = manifest(&Path::new(ROOT).join("testbed.toml"));
  let allowed: Vec<String> = declaration
    .get("check")
    .and_then(|check| check.get("base_libraries"))
    .and_then(Value::as_array)
    .expect("the declaration names the base libraries")
    .iter()
    .map(|one| one.as_str().expect("a base library is a name").to_owned())
    .collect();

  assert_eq!(
    allowed,
    [TRANSPORT.0.to_owned()],
    "the declaration allows the base library that is taken"
  );
}
