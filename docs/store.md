# The store

The store is a folder of files. One file is one secret: its name is the file's name, and its value is the
file's bytes. Nothing else is kept — no database, no index, no second copy — so a unit that reads a secret
reads the file by its name, exactly where it always stood, and the service that owns the folder is only the
one hand allowed to write into it on a call's word.

## What stands where

- **The store's folder** is the one its `dir` setting names. It is the deployment's own folder of files,
  and the service neither makes it nor moves it nor replaces it with anything of its own; where it does
  not stand, a write makes it and a read answers an empty space.
- **A space** is a folder the store serves as one owner's: the store's own folder, or a folder under it.
  Which folder a key names is `The space keys` below; what a key means — who holds it, whom it stands
  for, who may use it — the store is never told and never asks (`docs/api.md`, 「What stays the caller's」).
- **A secret** is a regular file in a space's folder whose name the store takes. A folder, a link and a
  name the store does not take are not secrets and are never listed, so the other files a deployment
  keeps in the same folder — its settings, its tokens, the folders its own work makes — stand beside the
  store's secrets untouched: the service neither writes them nor judges them nor moves them, and lists
  those of them that are plain files by the same rules it lists any secret, as the store always did.
- **A space's folder** is made, of mode `700`, at the first write into it, and is never made by a read.
  A folder that stands keeps the mode it has.

## The space keys

- **A key is a path under the store's folder, written as one name.** It is the key the caller hands and
  the folder the store opens, and nothing between the two: no table of keys, no registry, no renaming.
- **The store's own folder is the space of the key its `root_space` setting names,** `root` where none
  is set. That key names no folder under the store: it is the store's folder itself, which is where the
  deployment's own settings name its secrets. A folder of that name standing inside the store is then
  none, and no space.
- **Every other key names the folder of the same path under the store's folder.** `users/7` is the folder
  `users/7` under it, `units/3` the folder `units/3`, and a key of one segment a folder directly under it.
- **A key is at most four segments, each one to sixty-four bytes** of ASCII letters, digits, `.`, `_` and
  `-`, none beginning with a dot, none equal to `..` and none ending in `.previous`, and the whole key at
  most two hundred bytes. A key that is none of these is refused; the refusal does not repeat it, since a
  value pasted into the wrong box would be repeated with it. In a URL the key travels in one segment, so
  the `/` between its segments is written `%2F`.
- **The path a key names is never asked for:** it is read off the key, so no key reaches outside the
  store's folder and no key names a folder by where the machine keeps it.

## The name of a secret

- **A name is a plain file name:** one to two hundred bytes of ASCII letters, digits, `.`, `_` and `-`,
  beginning with no dot and not ending in `.previous`. A name that is none of these is refused.
- **A name is one file, never a path:** it carries no `/`, so a secret never stands deeper than its
  space's folder and a space is the only way down.
- **A name that stands as a folder in the space is no secret's name,** and is refused for a write: the
  folders other owners' spaces and the deployment's own work stand in are unreachable as names.

## The modes

- **A file the store writes is of mode `600`,** its owner reading and writing it and nobody else anything.
  The value a name held before is brought to `600` too, whichever way it came to be there.
- **A folder the store makes is of mode `700`.** The store never changes the mode of a folder it did not
  make, and never changes the mode of a file it did not write.

## The write

A write puts a whole value under a name, and never anything between:

- **The value is written whole to a hidden file beside the name, then moved onto it,** and both the file
  and the folder are brought to the disk, so a reader meets the value before it or the value after it and
  never half of either, and a move that outlived the machine's loss of power is the one the name holds.
- **The value a name held is kept by a second name on the same file** — the name, then `.previous` —
  taken up before the move, in place of any earlier one. The name never stands empty while a write runs,
  and no value is copied to be kept.
- **A name that stands is replaced only where the call says so,** and the call's answer says whether the
  write made the name or replaced it.
- **An empty value is refused,** so no write can empty a name; a name is emptied by removing it, which
  keeps what stood there as the previous value.
- **One write goes at a time,** under the store's own lock, off the threads the calls are served on; a
  write waits for the one before it and answers in its turn.
- **A write of lines laid over a value** reads the lines the name holds, lays the lines the call gives
  over them and writes the result as any other write does (`docs/api.md`, 「PUT
  `/spaces/{spaceKey}/secrets/{name}`」).

## What is read of a file, and what never is

- **The list reads a file's line keys,** and nothing else of its bytes: the text before each `=` of every
  line, in the order of the lines, repeats among them. These are answered only for a file of at most
  sixteen KiB that reads as UTF-8 text whose every line carries an `=`; a larger file, a file that is not
  text and a file with a line that carries none answer no keys at all. What the keys mean — a form, a
  kind, whose fields they are — is the caller's own reading, never the store's (`docs/api.md`,
  「What stays the caller's」).
- **No answer of any route carries a value,** a line's text after its `=` or a file's bytes; no route
  asks for one. A value leaves the store the way it came: as a file a unit opens by its own path.
- **Nothing a call carries is logged:** no value, no name and no key. The service's own lines say that it
  stood, that it stopped and what kept it from standing, and a refusal says what was wrong without
  repeating the name or the key it was about.

## The removal

- **A secret removed is moved aside, not destroyed:** the file is renamed onto its own `.previous`, in
  place of any earlier one, brought to mode `600`, and the folder is brought to the disk. A name that
  holds nothing is refused, and the removal of a name that is none answers what did not stand.
- **A space removed whole takes its folder and all it holds,** every file under it, the previous values
  among them, and answers how many files it held. A space whose folder does not stand holds none and is
  removed already. **The store's own folder is never removed:** it is the deployment's, and the units
  reading their secrets there would meet nothing.
