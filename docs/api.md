# Boundary API

bmo-secret is the secret store: it keeps the values a deployment hands its units by name, writes them as
files in one folder, and answers what stands under each name without ever answering the value itself. It is
a unit of its own — built, installed, run and tested alone — that holds no organisation of any kind: a call
is let in by its bearer token or by a unit's key (「Access」), and the key that names a space is a word the
caller hands and the store never interprets.

## How it stands alone

- **Nothing above it is needed.** The service stands with its folder, its address and its token. Where a
  deployment has no front of its own, the service is the store and its command line is the way in.
- **It calls only the account service its settings name.** With none named, no route, hook or background
  work reaches another unit, and the token alone lets a call in.
- **It knows no person, unit, company, role or agent.** No such word stands in its code, its documents or
  its answers; only `relations.toml` names the units its design lets call it. The caller decides whose space
  is whose and hands the key with every call (「What stays the caller's」).

## Versioning

The version is the set's (bmo-chat's `docs/conventions.md`, 「Versions」): a release tags the commit
`v<version>` and makes no commit, and a build reads its version off the tag, which the testbed hands it as
`BMO_VERSION`. The health route, the command's `--version` and the OpenAPI document's `info.version` answer
it; the workspace's version, which the package inherits, is a placeholder that never moves. This document
and `docs/openapi.json` change in the same commit as the boundary they state, and no change moves a
version.

- **Toward the next release,** a change to a contract an existing caller reads counts as a major step, an
  addition as a minor one, anything else as a patch.

## The contract

- **`docs/openapi.json` is the contract,** an OpenAPI 3.1 document written from the service's own types. A
  test fails where the committed document differs from what the code writes; the example `openapi` prints
  it again (`cargo run --example openapi`).
- **The document names no events, no webhooks and no harness tools.** The service keeps no stream, calls no
  caller back, and stands no MCP server of its own: agents reach the store through the front that guards
  it, and a harness that wants the store by hand takes its command line.

## Wire format

- **Bodies are JSON with camelCase keys.** Times are one integer of epoch milliseconds and end in `At`.
  Counts are integers. A field marked `?` may be absent or null.
- **Every route takes a bearer,** `/health` included: `Authorization: Bearer <token or key>` (「Access」). A
  request without one is refused 401 `unauthorized`.
- **A space key** in a path is the key of 「The space keys」 (`docs/store.md`), percent-encoded as one URL
  segment, so the `/` between two of its segments travels as `%2F`.
- **A secret name** in a path is the name of 「The name of a secret」 (`docs/store.md`), percent-encoded as
  one URL segment; no name carries a `/` in the first place.
- **No body and no answer carries a value,** and no route asks for one (`docs/store.md`, 「What is read of
  a file, and what never is」). A value is written; it is never read back over HTTP.
- **A refusal** is a status and a body of two keys: `code`, a kebab-case word listed under 「Codes」, and
  `error`, one English sentence saying what was wrong. A caller matches on `code`, never on `error`. A
  refusal about a name or a key does not repeat it.

## Access

- **The service's token lets a call into every route.**
- **A unit's key lets a call in where its unit holds what the route asks,** and only where the settings name
  an account service. A bearer that is not the token is taken as a key and asked of that service: `viewer`
  for `GET` and `HEAD` and `editor` for every other method, on `secret/space:*` for the spaces' routes and on
  `secret/health:root` for `/health`. It is judged on the spaces as a whole, never on one space's key.
- **A key of no unit, or of a unit without the relation, is refused 403 `forbidden`;** where the account
  service does not answer, a key is refused 503 `unchecked`. With no account service named, a bearer that is
  not the token is refused 401 `unauthorized`.
- **What the design allows is `relations.toml`,** declared as the service starts, in the background, under the
  store's own key, `env/identity/secret.token` of the platform's data root. An account service that is not
  reached or is failing is asked again; a refusal is said once and not asked again.

## The things it holds

- **A space** is the store's own folder, or a folder under it named by a key: `root`, or the key the
  settings name, for the store's own folder, and every other key the path of its folder under it.
- **A secret** is one regular file in a space's folder, known by its name, its size and the time it last
  changed; beside these, a list answers the keys of its lines where the file is small enough and shaped
  enough for them to be read.
- **The previous value** of a name is the file `<name>.previous`, the value the last write or removal left
  behind. It is no secret: it is never listed, and no name ends in it.

## Routes

Every route is under a bearer (「Access」). A space's routes answer nothing about a space whose folder does not
stand: its list is empty and its count is none.

| Route | What it does |
| --- | --- |
| `GET /health` | Says the service stands, its folder is open and its store is where its settings name it |
| `GET /spaces/{spaceKey}/secrets` | Every secret the space holds, as `docs/store.md` lists them, in the order of their names |
| `PUT /spaces/{spaceKey}/secrets/{name}` | A value written under a name, whole, and the previous one kept |
| `DELETE /spaces/{spaceKey}/secrets/{name}` | The secret moved aside to `<name>.previous` |
| `GET /spaces/{spaceKey}` | Whether the space stands and how many files it holds, every file under its folder counted, a previous value and a deployment's own file among them |
| `DELETE /spaces/{spaceKey}` | The space removed whole, with how many files it held; the store's own folder is refused |

### GET `/health`

`{"ready": true, "dir": <the store's folder>}`, where `dir` is where the store stands, as the settings name
it, and is no secret's name and no value.

### GET `/spaces/{spaceKey}/secrets`

`{"secrets": [...]}`, each one:

| Field | Meaning |
| --- | --- |
| `name` | The file's name |
| `bytes` | The file's size |
| `changedAt` | When it last changed, in epoch milliseconds |
| `keys?` | The keys before each `=` of its lines, in the order of the lines, repeats among them — answered only for a file of at most sixteen KiB of UTF-8 text whose every line carries an `=`, and absent for every other file |

The list is no page: a space holds what its folder holds, and all of it is answered at once. A key the
service cannot take is refused 400 `bad-space`.

### PUT `/spaces/{spaceKey}/secrets/{name}`

The body is the value and how to take it:

| Field | Meaning |
| --- | --- |
| `value` | The value, as text or under `encoding` |
| `replace?` | True where a name that stands may be replaced; false or absent refuses one 409 `secret-exists` |
| `encoding?` | `text` (the default) or `base64`, which is how a value that is not text travels |
| `fields?` | True to lay the lines of `value` over the lines the name holds instead of writing it whole |

Answers `{"name": …, "bytes": …, "changedAt": …}` and nothing else: 201 where the name was made, 200 where
a value it held was replaced. `fields` answers 200 or 201 the same way, and takes the name as a text value
where it holds nothing yet.

Refused: 400 `bad-space`, 400 `bad-name`, 400 `empty-value`, 400 `bad-value` (a value that does not decode
as base64), 400 `not-text` (a `fields` write of a value or a standing file that is not text), 409
`secret-exists`, 409 `not-a-file` and 409 `not-a-folder` (the name, the previous value or the space stands
as something else), 409 `name-is-a-folder` (the name stands as a folder in the space).

### DELETE `/spaces/{spaceKey}/secrets/{name}`

204 where the secret stood and was moved aside; 404 `not-found` where no secret stands under the name,
which is also what a space whose folder does not stand answers. Refused 400 `bad-space` and 400 `bad-name`.

### GET `/spaces/{spaceKey}`

`{"key": …, "files": …}` — the key as the call handed it, and the count of files under the space's folder,
which is none where the folder does not stand. The count is what a caller judges a removal against: a
space holding files is a space holding something.

### DELETE `/spaces/{spaceKey}`

`{"key": …, "files": …}`, the count it removed. 200 where the folder stood, and where it did not — a space
never written holds none. Refused: 400 `bad-space`, and 403 `root-space` for the store's own folder, which
is the deployment's own and is never removed.

## Codes

| Code | Status | When |
| --- | --- | --- |
| `unauthorized` | 401 | No bearer, or one that is not the token where no account service is named |
| `forbidden` | 403 | A key of no unit, or of a unit without the relation the route asks |
| `unchecked` | 503 | A key the account service did not answer for |
| `bad-space` | 400 | The key names no space (`docs/store.md`, 「The space keys」) |
| `bad-name` | 400 | The name is no secret's (`docs/store.md`, 「The name of a secret」) |
| `empty-value` | 400 | The value to write is empty |
| `bad-value` | 400 | A base64 value that does not decode |
| `not-text` | 400 | A `fields` write over bytes that are not text |
| `not-found` | 404 | No secret stands under the name |
| `root-space` | 403 | The store's own folder asked for removal |
| `secret-exists` | 409 | The name stands and `replace` was not said |
| `not-a-file` | 409 | The name or its previous value stands as something other than a file |
| `not-a-folder` | 409 | The key stands as something other than a folder |
| `name-is-a-folder` | 409 | The name stands as a folder in the space, and so is none of the space's secrets |
| `failed` | 500 | The folder, the file or the move could not be done, said without the name |

## The binary

`bmo-secret` with no subcommand is the service. Each setting is given as an argument or, where the argument
is absent, in the environment, or, where neither names it, in the settings file (「The settings file」).

| Command | Argument | Environment | Meaning |
| --- | --- | --- | --- |
| every command | `--settings` | `SECRET_SETTINGS` | the settings file; `settings.toml` in the folder above the one holding the binary where absent |
| the service | `--listen` | `SECRET_LISTEN` | the IP address and port to listen on, on loopback; the settings' `listen` where absent |
| the service | `--dir` | `SECRET_DIR` | the store's folder; the settings' `dir` where absent |
| the service, `ls`, `put`, `rm` | `--root-space` | `SECRET_ROOT_SPACE` | the key naming the store's own folder, which is the space a reading command works in where it names none; the settings' `root_space`, or `root`, where absent |
| `health`, `ls`, `put`, `rm` | `--address` | `SECRET_ADDRESS` | the service's address; `http://` and the settings' `listen` where absent |
| `health`, `ls`, `put`, `rm` | `--token` | `SECRET_TOKEN` | the bearer token itself |
| `health`, `ls`, `put`, `rm` | `--token-file` | `SECRET_TOKEN_FILE` | the file holding the token, where no token is given; the settings' `token_file` where absent |
| `ls`, `put`, `rm` | `--space` | — | the space the command works in; the settings' `root_space` where absent |
| `put`, `rm` | the name | — | the secret's name, as `docs/store.md` takes it |
| `account-settings` | `--account-url`, `--account-token-file`, `--platform-data-root` | — | what the settings file is to name where it does not |

### The settings file

The settings file is TOML with seven keys, each optional: `listen`, the IP address and port the service
listens on and `health`, `ls`, `put` and `rm` reach it at; `dir`, the store's folder; `root_space`, the key
naming that folder as a space, `root` where absent; `token_file`, the file holding the bearer token;
`account_url`, the account service's address; `account_token_file`, the file holding the token that service
is asked with; and `platform_data_root`, the platform's data root, whose `env/identity` folder holds the
store's key. Where `account_url` is absent or empty the store stands alone. A path is read as it is written, except a leading `~/`, which stands for the home of the user the command
runs as. A key it does not name refuses the file. The service and the reading commands read the same file,
so a command reaches the service at the address the service was told to listen on, with the token it was
told to take, at the folder it was told to keep.

- **A file `--settings` or `SECRET_SETTINGS` names must read,** or the command stops with a sentence saying
  why.
- **The file beside the release is read only where it stands:** `settings.toml` in the folder above the
  binary's own, the binary's path read with every link resolved, so a binary linked under another name
  reads its release's settings too. Where it stands nowhere, every setting comes from the arguments and the
  environment alone.

### The service

The service stands where every setting is there: an address to bind, on loopback, a folder to keep and a
token to take. A setting missing or not read, an address not on loopback, a token file that does not read or
holds nothing, a store folder that cannot be opened for reading, or an `account_url` with no readable
`account_token_file` or no `platform_data_root` stops the service before it serves anything, with an English sentence on standard error and a non-zero exit. A folder that does not stand yet
is open: the first write makes it, and until then every space is empty.

Once the port is bound the routes are served. The service stops on SIGTERM or SIGINT by draining: it takes
nothing new, the port closes, a call already received is answered to its end — a write in the middle of its
move finishes its move — and the process exits 0 within the drain deadline of ten seconds, or at once on a
second signal, saying on standard error when the stop began and where the drain was cut.

### `health`

Asks `GET /health` at the address its settings, the environment or `--address` name, with the token they
name, waiting at most five seconds. It exits 0 with one English sentence on standard output where the
service answers ready, naming the folder it keeps; anything else exits 1 with a sentence on standard error
saying what it found.

### `account-settings`

Adds to the file `--settings` names each of `account_url`, `account_token_file` and `platform_data_root` that
it lacks, keeping every line that stands, and prints one line for each. Where a key it lacks is given empty,
the file is left as it is.

### `ls`, `put` and `rm`

The three commands are the store's hand at a terminal, and each one reaches the service over the same routes
every other caller does: nothing here writes the folder behind the service's back, so a name written at a
terminal and a name written by a caller stand under one lock, one set of rules and one previous value.

- **`ls`** prints one line per secret the space holds, in the order of their names: the time it last
  changed in the machine's own zone as `YYYY-MM-DD HH:MM`, two spaces, then the name. Never a value, never a
  key, never a count. An empty space prints nothing and exits 0.
- **`put`** writes one value under one name, replacing what stands there and keeping it as the previous
  value, as `bmo-secret` always did at a terminal. Where standard input is the terminal, the value is asked
  for there, one line, read with nothing echoed and never shown again; where it is not, the whole of
  standard input is the value. Either way the value is written ended by a single newline, so the file reads
  as a line, which is how every reader that trims a value expects it. It prints one line saying what it
  wrote — the name, the bytes and where it stands — and nothing of the value. A value of nothing is refused,
  and so is a name the store does not take.
- **`rm`** takes a secret away, leaving the value it held as the previous value, and prints the name it
  took. A name holding nothing is refused with the sentence the service answered.

Each of the three is refused with a sentence and a non-zero exit where the service answers an error, where
it does not answer at all, or where no address or no token is to be had.

## The deployed service

- **Its settings are the file `settings.toml` in its data root,** which each release links as its own
  `settings.toml` (「The settings file」), so the unit, `health` and the three commands read one address, one
  folder, one root key and one token file. An install writes the file with the port it chose, the
  deployment's folder of files as its `dir`, and the token file the install minted beside every other
  unit's. A deployment that finds no settings file in the data root writes one naming `127.0.0.1:3242`, the
  service's preferred port, the data root's `env/` as its folder and the token file in the same place, and
  never changes a file that stands.
- **Its store is the deployment's own folder of files,** the data root's `env/` where the set installs it:
  the files that stood there when the service came stand there when it leaves. The service keeps nothing of
  its own there — no index, no journal, no state of its own — so the folder is the store, and a deployment
  of the service changes nothing in it.
- **It runs as the user unit `bmo-secret.service`,** the repository's one service, from the release binary
  in its deploy tree under `~/.local/share/bmo-secret`. A deployment links the binary into the folder
  holding `bmo`, so `bmo-secret ls` and `bmo-secret put <name>` are the command's own, answering through the
  service at the address and token its settings name.
- **A deployment makes the store's key** at `env/identity/secret.token` of the platform's data root where none
  stands, and runs `account-settings` with the address `env/web.env` gives as `WEB_ADDRESS`, the token file
  `env/web.token` and that data root. A machine without them leaves the store standing alone.
- **Its bearer token is the file the install mints in the data root's `env/`** beside every other unit's,
  kept across deployments; a caller is given the same token through its own settings.
- **Its data root holds only its settings and its token file's path:** nothing to back up beyond what the
  deployment's own backup of its folder of files already takes, and no snapshot of its own to make. A
  deployment waits on the binary's `health` before it watches the unit stay up.
- **A stop waits for the drain.** systemd sends one SIGTERM and waits with no clock of its own for the
  service to end, which the service's drain deadline bounds (「The service」); it never escalates to a kill.

Tests in `tests/` hold the unit and the health to the release's settings and no address of their own, the
deployment's settings and the install's to one folder, one root key and one token file, and the unit command
link to the release's own binary.

## What stays the caller's

The store answers what stands under a name in a space. Everything about whose space is whose, and everything
built on what a file's line keys mean, stands with the caller and names nothing here:

- **Who may use which space,** and by what right: who is signed in, what standing they hold, which spaces
  are theirs, which are shared, and what a refusal of one says. The service trusts a call it lets in
  completely: whatever space key that call hands is the key the store opens.
- **Which keys there are,** what they are named for, and where their folders came from. A key is a path
  under the store's folder and nothing more; a caller who names keys after people, units or machines keeps
  that naming in its own code.
- **What a file's line keys mean** — a form, a kind, whose fields they are, whether one is offered to whom,
  and what a value that is not offered is refused for. The service reports keys in the order the lines hold
  them; it never names a kind, never holds a list of them and never refuses a value for the shape it reads.
- **Whether a name may be had at all,** and by whom: the store takes any name the rules of
  `docs/store.md` take, in any space a call hands.
- **The value's journey after it stands:** who is handed the name, who opens the file, and what is redacted
  from what a value was put into.
