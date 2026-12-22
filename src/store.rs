//! The store (docs/store.md): the folder of files one space's secrets stand in, the write that puts a whole
//! value under a name and keeps the one before, the read of a file's line keys, and the removals. No route
//! answers a value and nothing here logs one; the keys of a file's lines are all the bytes this module reads
//! of a file for a list, and they are answered as they stand, with no meaning attached.

use std::fs::{self, DirBuilder, File, Metadata, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use crate::refusal::Refusal;
use crate::space::{PREVIOUS, Space};
use crate::wire::{SecretEntry, SecretKept};

/// The longest name the store takes, so the name with the store's own suffix stays a file name.
const NAME_MAX: usize = 200;
/// A file's mode: its owner reads and writes it, and nobody else anything.
const FILE_MODE: u32 = 0o600;
/// The folder's mode, where the store makes it.
const FOLDER_MODE: u32 = 0o700;
/// The largest file whose line keys are read: a file of fields is at most twenty short lines.
const KEYS_TEXT_MAX: u64 = 16 * 1024;

/// The folder the store writes, and the lock that takes its writes one at a time.
#[derive(Debug)]
pub struct Store {
  folder: PathBuf,
  writing: Mutex<()>,
}

/// What a write did: made a name, or replaced the value one held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
  Made,
  Replaced,
}

impl Store {
  pub fn folder(&self) -> &Path {
    &self.folder
  }

  /// The store opened for use: the folder stands as a folder, or stands nowhere at all and the first write
  /// makes it. A file, a link or anything else in its place is refused, since the store is that folder.
  pub fn open(folder: impl Into<PathBuf>) -> Result<Self, String> {
    let store = Self {
      folder: folder.into(),
      writing: Mutex::new(()),
    };
    let standing = store.folder.as_path();

    match fs::symlink_metadata(standing) {
      Ok(what) if what.is_dir() => Ok(store),
      Ok(_) => Err(format!(
        "the store's folder {} is something other than a folder, and the store is that folder",
        standing.display()
      )),
      Err(why) if why.kind() == ErrorKind::NotFound => Ok(store),
      Err(why) => Err(format!("the store's folder {} cannot be read: {why}", standing.display())),
    }
  }

  fn lock(&self) -> MutexGuard<'_, ()> {
    self.writing.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Every secret the space holds, in the order of their names: its regular files whose names the store
  /// takes, each with the keys of its lines where they can be read. A space whose folder does not stand
  /// holds none.
  pub fn list(&self, space: &Space) -> Result<Vec<SecretEntry>, Refusal> {
    let entries = match fs::read_dir(&space.folder) {
      Ok(entries) => entries,
      Err(why) if why.kind() == ErrorKind::NotFound => return Ok(vec![]),
      Err(why) => return Err(Refusal::failed("the space's folder cannot be read", &why)),
    };
    let mut listed = vec![];

    for entry in entries {
      let entry = entry.map_err(|why| Refusal::failed("the space's folder cannot be read", &why))?;
      let Ok(name) = entry.file_name().into_string() else { continue };

      if named(&name).is_err() {
        continue;
      }

      // An entry's own metadata does not follow a link, so a link is passed over with a folder.
      match entry.metadata() {
        Ok(what) if what.file_type().is_file() => listed.push(SecretEntry {
          name,
          bytes: size_of(&what),
          changed_at: changed_at(&what),
          keys: keys_of(&entry.path()),
        }),
        _ => {}
      }
    }

    listed.sort_by(|one, other| one.name.cmp(&other.name));

    Ok(listed)
  }

  /// How many files the space holds, every file under its folder counted, a previous value and the
  /// deployment's own file among them; none where the folder does not stand.
  pub fn files_in(&self, space: &Space) -> Result<i64, Refusal> {
    match fs::symlink_metadata(&space.folder) {
      Ok(what) if what.is_dir() => {
        files_under(&space.folder).map_err(|why| Refusal::failed("the space's folder cannot be read", &why))
      }
      Ok(_) => Err(Refusal::conflict(
        "not-a-folder",
        "the key stands in the store's folder as something other than a folder",
      )),
      Err(why) if why.kind() == ErrorKind::NotFound => Ok(0),
      Err(why) => Err(Refusal::failed("the space's folder cannot be read", &why)),
    }
  }

  /// The space removed whole, answering how many files it held; a space whose folder does not stand holds
  /// none and is removed already. The store's own folder is the deployment's and is refused.
  pub fn remove_space(&self, space: &Space) -> Result<i64, Refusal> {
    if space.is_root {
      return Err(
        Refusal::forbidden("the store's own folder is the deployment's and is never removed")
          .coded("root-space"),
      );
    }

    let _writing = self.lock();
    let held = self.files_in(space)?;

    match fs::remove_dir_all(&space.folder) {
      Err(why) if why.kind() != ErrorKind::NotFound => {
        return Err(Refusal::failed("the space's folder cannot be removed", &why));
      }
      _ => {}
    }

    Ok(held)
  }

  /// `value` written under `name` in the space: whole to a hidden file of mode 600 beside it, then moved
  /// onto the name. A name that stands is replaced only where `replace` says so, and the value it held stays
  /// as `<name>.previous`.
  pub fn put(
    &self,
    space: &Space,
    name: &str,
    value: &[u8],
    replace: bool,
  ) -> Result<(SecretKept, Written), Refusal> {
    named(name)?;

    let writing = self.lock();

    self.write(&writing, space, name, value, replace)
  }

  // The write itself, for a caller already holding the store's lock.
  fn write(
    &self,
    _writing: &MutexGuard<'_, ()>,
    space: &Space,
    name: &str,
    value: &[u8],
    replace: bool,
  ) -> Result<(SecretKept, Written), Refusal> {
    if value.is_empty() {
      return Err(Refusal::bad("the value is empty").coded("empty-value"));
    }

    let folder = &space.folder;
    let path = folder.join(name);
    let previous = folder.join(format!("{name}{PREVIOUS}"));
    let standing = stands_as_file(&path)?;

    stands_as_file(&previous)?;

    if standing && !replace {
      return Err(Refusal::conflict(
        "secret-exists",
        "a secret stands under the name, and replacing it was not asked",
      ));
    }

    DirBuilder::new()
      .recursive(true)
      .mode(FOLDER_MODE)
      .create(folder)
      .map_err(|why| Refusal::failed("the space's folder cannot be made", &why))?;

    let hidden = folder.join(format!(".{name}.{}.writing", std::process::id()));
    let moved = written_whole(&hidden, value).and_then(|()| {
      if standing {
        // The value standing is kept by a second name on the same file, so the name never stands empty.
        removed_if_there(&previous)?;
        fs::hard_link(&path, &previous)?;
        fs::set_permissions(&previous, Permissions::from_mode(FILE_MODE))?;
      }

      fs::rename(&hidden, &path)?;
      synced(folder)
    });

    if let Err(why) = moved {
      let _ = fs::remove_file(&hidden);

      return Err(Refusal::failed("the value could not be written", &why));
    }

    let written = fs::symlink_metadata(&path)
      .map_err(|why| Refusal::failed("the value written cannot be read", &why))?;
    let what = if standing { Written::Replaced } else { Written::Made };

    Ok((
      SecretKept {
        name: name.to_owned(),
        bytes: size_of(&written),
        changed_at: changed_at(&written),
      },
      what,
    ))
  }

  /// The `field=value` lines of `given` laid over the lines the secret under `name` holds, read and written
  /// under one lock: each given line replaces the line of its field, every other line stands, and a field the
  /// secret did not hold is added after them; a name that holds nothing yet takes the lines given.
  pub fn put_fields(
    &self,
    space: &Space,
    name: &str,
    given: &[u8],
  ) -> Result<(SecretKept, Written), Refusal> {
    named(name)?;

    let text = |bytes: Vec<u8>| {
      String::from_utf8(bytes).map_err(|_| Refusal::bad("a value of fields is not text").coded("not-text"))
    };
    let given = text(given.to_vec())?;
    let writing = self.lock();
    let path = space.folder.join(name);
    let standing = if stands_as_file(&path)? {
      text(fs::read(&path).map_err(|why| Refusal::failed("the value standing cannot be read", &why))?)?
    } else {
      String::new()
    };

    self.write(&writing, space, name, fields_laid_over(&standing, &given).as_bytes(), true)
  }

  /// The secret under `name` in the space moved aside to `<name>.previous`, in place of any earlier one.
  pub fn remove(&self, space: &Space, name: &str) -> Result<(), Refusal> {
    named(name)?;

    let _writing = self.lock();
    let folder = &space.folder;
    let path = folder.join(name);
    let previous = folder.join(format!("{name}{PREVIOUS}"));

    if !stands_as_file(&path)? {
      return Err(Refusal::absent("no secret stands under the name"));
    }

    stands_as_file(&previous)?;

    fs::rename(&path, &previous)
      .and_then(|()| fs::set_permissions(&previous, Permissions::from_mode(FILE_MODE)))
      .and_then(|()| synced(folder))
      .map_err(|why| Refusal::failed("the secret could not be moved aside", &why))
  }
}

/// Whether a plain file stands at `path`: none where nothing does, and a refusal where a folder or another
/// kind of entry does, since the store writes a file and nothing else. The refusal names nothing, since the
/// name a call asked for is the thing a value pasted into the wrong box would be repeated with.
fn stands_as_file(path: &Path) -> Result<bool, Refusal> {
  match fs::symlink_metadata(path) {
    Ok(what) if what.file_type().is_file() => Ok(true),
    Ok(what) if what.is_dir() => Err(Refusal::conflict(
      "name-is-a-folder",
      "the name stands in the space as a folder, and a folder is no secret's name",
    )),
    Ok(_) => Err(Refusal::conflict(
      "not-a-file",
      "the name stands in the space as something other than a file, a folder or a link",
    )),
    Err(why) if why.kind() == ErrorKind::NotFound => Ok(false),
    Err(why) => Err(Refusal::failed("the space's folder cannot be read", &why)),
  }
}

/// Whether `name` is one the store takes: a plain file name of letters, digits, `.`, `_` and `-`, beginning
/// with no dot and not ending in `.previous`. The refusal does not repeat the name, since a value pasted into
/// the wrong box would be repeated with it.
fn named(name: &str) -> Result<(), Refusal> {
  let plain = !name.is_empty()
    && name.len() <= NAME_MAX
    && name
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    && !name.starts_with('.')
    && !name.ends_with(PREVIOUS);

  if plain {
    Ok(())
  } else {
    Err(Refusal::bad(format!(
      "the name is no secret's: a plain file name of at most {NAME_MAX} letters, digits, `.`, `_` and `-`, \
       beginning with no dot and not ending in `{PREVIOUS}`"
    ))
    .coded("bad-name"))
  }
}

fn size_of(standing: &Metadata) -> i64 {
  i64::try_from(standing.len()).unwrap_or(i64::MAX)
}

fn changed_at(standing: &Metadata) -> i64 {
  standing
    .modified()
    .ok()
    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
    .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The keys before each `=` of a file's lines, in the order of the lines, repeats among them: answered only
/// where the whole file is at most `KEYS_TEXT_MAX` of UTF-8 text whose every line carries an `=` and holds at
/// least one line, and nowhere else (`docs/store.md`, 「What is read of a file, and what never is」).
fn keys_of(path: &Path) -> Option<Vec<String>> {
  let mut text = String::new();

  File::open(path).ok()?.take(KEYS_TEXT_MAX + 1).read_to_string(&mut text).ok()?;

  if text.len() as u64 > KEYS_TEXT_MAX {
    return None;
  }

  let keys = text
    .lines()
    .map(|line| line.split_once('=').map(|(key, _)| key.to_owned()))
    .collect::<Option<Vec<String>>>()?;

  (!keys.is_empty()).then_some(keys)
}

/// The `field=value` lines of `given` laid over those of `standing`: each given line replaces the standing
/// line of its field, the field being what comes before its first `=`, every other standing line stays where
/// it was, and a field `standing` did not hold is added after them, each line ended by a newline.
fn fields_laid_over(standing: &str, given: &str) -> String {
  let field = |line: &str| line.split_once('=').map(|(field, _)| field.trim().to_owned());
  let mut given: Vec<(Option<String>, &str)> = given
    .lines()
    .filter(|line| !line.trim().is_empty())
    .map(|line| (field(line), line))
    .collect();
  let mut lines = Vec::new();

  for line in standing.lines() {
    let replacing =
      field(line).and_then(|held| given.iter().position(|(other, _)| other.as_ref() == Some(&held)));

    match replacing {
      Some(at) => lines.push(given.remove(at).1),
      None => lines.push(line),
    }
  }

  lines.extend(given.into_iter().map(|(_, line)| line));
  lines.iter().map(|line| format!("{line}\n")).collect()
}

/// Every file under a folder, its folders' files among them; a link is counted as the file it is and never
/// followed.
fn files_under(folder: &Path) -> io::Result<i64> {
  let mut count = 0;

  for entry in fs::read_dir(folder)? {
    let entry = entry?;

    count += if entry.file_type()?.is_dir() { files_under(&entry.path())? } else { 1 };
  }

  Ok(count)
}

/// `value` written whole to a new file of mode 600 and brought to the disk.
fn written_whole(path: &Path, value: &[u8]) -> io::Result<()> {
  removed_if_there(path)?;

  let mut file = OpenOptions::new().write(true).create_new(true).mode(FILE_MODE).open(path)?;

  file.write_all(value)?;
  file.sync_all()
}

fn removed_if_there(path: &Path) -> io::Result<()> {
  match fs::remove_file(path) {
    Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
    _ => Ok(()),
  }
}

// A folder's own entry brought to the disk, so a move onto a name outlives a crash.
fn synced(folder: &Path) -> io::Result<()> {
  File::open(folder)?.sync_all()
}
