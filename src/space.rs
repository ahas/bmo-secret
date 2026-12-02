//! The space keys (docs/store.md, 「The space keys」): a key is a path under the store's folder, written as
//! one name, and the store opens the folder it names and nothing else. What a key means is the caller's;
//! nothing here interprets it.

use std::path::{Path, PathBuf};

use crate::refusal::Refusal;

/// The most segments a key holds.
const SEGMENTS_MOST: usize = 4;
/// The longest one segment of a key may be.
const SEGMENT_MAX: usize = 64;
/// The longest a whole key may be.
const KEY_MAX: usize = 200;
/// What the value a name held before is kept under: the name, then this. A key's segment ends in no such
/// thing, since no space's folder is a previous value.
pub const PREVIOUS: &str = ".previous";

/// The space one call works in: the store's own folder, or a folder under it.
#[derive(Clone, Debug)]
pub struct Space {
  /// The key as the call handed it.
  pub key: String,
  /// The folder the key names.
  pub folder: PathBuf,
  /// Whether this is the store's own folder, which is no space to remove.
  pub is_root: bool,
}

impl Space {
  /// The space the key names under `store`: the store's own folder where the key is the root key, and the
  /// folder of the same path under it wherever it is not. A key that names no space is refused, and the
  /// refusal does not repeat the key.
  pub fn read(key: &str, root_space: &str, store: &Path) -> Result<Self, Refusal> {
    if key == root_space {
      return Ok(Self {
        key: key.to_owned(),
        folder: store.to_path_buf(),
        is_root: true,
      });
    }

    if !shaped(key) {
      return Err(Refusal::bad(format!(
        "the key names no space: at most {SEGMENTS_MOST} segments of letters, digits, `.`, `_` and `-`, each \
         one to {SEGMENT_MAX} bytes, none beginning with a dot, none `..` and none ending in `{PREVIOUS}`, \
         and the whole key at most {KEY_MAX} bytes"
      ))
      .coded("bad-space"));
    }

    Ok(Self {
      key: key.to_owned(),
      folder: store.join(key),
      is_root: false,
    })
  }
}

/// Whether `key` is one the store takes: a path of segments under the store's folder that cannot lead out
/// of it and cannot name a hidden file or a previous value.
pub fn shaped(key: &str) -> bool {
  !key.is_empty()
    && key.len() <= KEY_MAX
    && key.split('/').count() <= SEGMENTS_MOST
    && key.split('/').all(segment_shaped)
}

fn segment_shaped(segment: &str) -> bool {
  !segment.is_empty()
    && segment.len() <= SEGMENT_MAX
    && segment != ".."
    && !segment.starts_with('.')
    && !segment.ends_with(PREVIOUS)
    && segment
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}
