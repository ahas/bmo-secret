//! No Hangul in code, tests or the deploy unit: the service answers in English and in codes, and the words a
//! person reads in another language are the web console's language packs.

use std::fs;
use std::path::Path;

use crate::support;

use support::{ROOT, files_under, shown};

/// Every directory the repository writes by hand: the code, its tests, the example and the deploy unit.
const READ: [&str; 4] = ["src", "tests", "examples", "deploy"];

/// The Hangul syllables block, U+AC00 to U+D7A3, named by code point so this file holds none of it.
fn is_hangul(one: char) -> bool {
  ('\u{AC00}'..='\u{D7A3}').contains(&one)
}

/// Each line of `text` holding Hangul, as `path:line`.
fn hangul_lines(path: &Path, text: &str) -> Vec<String> {
  text
    .lines()
    .enumerate()
    .filter(|(_, line)| line.chars().any(is_hangul))
    .map(|(number, _)| format!("{}:{}", shown(path), number + 1))
    .collect()
}

#[test]
fn no_hangul_in_code_or_tests() {
  let found: Vec<String> = READ
    .iter()
    .map(|dir| Path::new(ROOT).join(dir))
    .flat_map(|dir| files_under(&dir))
    .flat_map(|path| {
      let bytes = fs::read(&path).expect("a file is readable");
      hangul_lines(&path, &String::from_utf8_lossy(&bytes))
    })
    .collect();

  assert!(found.is_empty(), "these lines hold Hangul: {found:?}");
}

#[test]
fn the_range_is_the_whole_syllables_block() {
  let first = char::from_u32(0xAC00).expect("a code point");
  let last = char::from_u32(0xD7A3).expect("a code point");
  let line = format!("ok\nsays {first}\nfine\nends {last}");

  assert_eq!(hangul_lines(Path::new("sample"), &line), ["sample:2", "sample:4"]);

  let outside = [char::from_u32(0xABFF), char::from_u32(0xD7A4)].map(|one| one.expect("a code point"));
  assert!(!outside.into_iter().any(is_hangul));
}
