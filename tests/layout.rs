//! The repository's layout: one Cargo package at the root and no other build tool's manifest, no directory
//! named after its parent, and a README whose folder table names every top-level folder and no other.

use std::fs;
use std::path::Path;

use crate::support;

use support::{ROOT, files_under, is_skipped, shown};

/// File names that declare a package or a project to some other build tool.
const OTHER_MANIFESTS: [&str; 12] = [
  "package.json",
  "bun.lock",
  "bun.lockb",
  "deno.json",
  "pnpm-workspace.yaml",
  "pyproject.toml",
  "setup.py",
  "go.mod",
  "Gemfile",
  "pom.xml",
  "build.gradle",
  "Makefile",
];

/// The top-level folders the README's table is asked to name: every one but what no build reads.
const UNNAMED: [&str; 2] = ["target", ".git"];

fn root_folders() -> Vec<String> {
  fs::read_dir(ROOT)
    .expect("the repository root is readable")
    .map(|entry| entry.expect("a root entry is readable").file_name().to_string_lossy().into_owned())
    .filter(|name| Path::new(ROOT).join(name).is_dir() && !UNNAMED.contains(&name.as_str()))
    .collect()
}

#[test]
fn only_cargo_manifests_at_the_root() {
  let found: Vec<String> = fs::read_dir(ROOT)
    .expect("the repository root is readable")
    .map(|entry| entry.expect("a root entry is readable").file_name().to_string_lossy().into_owned())
    .filter(|name| OTHER_MANIFESTS.contains(&name.as_str()))
    .collect();

  assert!(found.is_empty(), "the root holds {found:?}; only Cargo manifests belong there");
}

#[test]
fn the_repository_is_one_package_and_holds_no_other_manifest() {
  let found: Vec<String> = files_under(Path::new(ROOT))
    .into_iter()
    .filter(|path| path.file_name().is_some_and(|name| name == "Cargo.toml"))
    .map(|path| shown(&path))
    .collect();

  assert_eq!(found, ["Cargo.toml"], "the repository is one package at its root");
}

#[test]
fn no_directory_is_named_after_its_parent() {
  fn nested(dir: &Path, twins: &mut Vec<String>) {
    let parent = dir.file_name().map(|name| name.to_string_lossy().into_owned());

    for entry in fs::read_dir(dir).expect("a directory is readable") {
      let entry = entry.expect("an entry is readable");
      let name = entry.file_name().to_string_lossy().into_owned();

      if !entry.file_type().expect("an entry's type is readable").is_dir() || is_skipped(&name) {
        continue;
      }

      if parent.as_deref() == Some(name.as_str()) {
        twins.push(entry.path().display().to_string());
      }

      nested(&entry.path(), twins);
    }
  }

  let mut twins = Vec::new();
  nested(Path::new(ROOT), &mut twins);

  assert!(twins.is_empty(), "these directories repeat their parent's name: {twins:?}");
}

#[test]
fn the_readme_names_every_top_level_folder_and_no_other() {
  let readme = fs::read_to_string(Path::new(ROOT).join("README.md")).expect("the README reads");
  let named: Vec<String> = readme
    .lines()
    .skip_while(|line| !line.starts_with("| Folder"))
    .skip(2)
    .take_while(|line| line.starts_with('|'))
    .filter_map(|line| {
      line
        .split('|')
        .nth(1)
        .map(|cell| cell.trim().trim_matches('`').trim_end_matches('/').to_owned())
    })
    .filter(|cell| !cell.is_empty() && !cell.contains(' '))
    .collect();

  let mut standing = root_folders();
  standing.sort();
  let mut named_sorted = named.clone();
  named_sorted.sort();

  assert_eq!(
    named_sorted, standing,
    "the README's folder table and the folders the root holds differ"
  );
}
