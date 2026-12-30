# Working in bmo-secret

These rules hold every change to this repository.

## The documents come first

- **A document is optional.** Where one is written, it states concise structural facts and goals only, as
  "feature A works through B"; an existing one that says far more may be cut down to that.
- A document states what is true now: no change history, no rationale told through an earlier design, no
  pasted source, signature or config fragment, and no file-and-line pins.

## Boundaries

- **It runs on its own.** Building, running and testing the store needs no context from another repository:
  no document, policy file or setting of another service, and no checkout beside it but the base libraries:
  the transport crate, whose road a call to a service standing on this machine travels, the account
  service's client and, for the tests alone, the testing crate.
- **It calls only the account service its settings name.** It declares its relations there and asks it whose
  a key is; with none named, no route, hook or background work reaches another unit and the token alone lets
  a call in. What it keeps, it keeps in its own folder.
- **It knows no caller and no organisation.** No person, unit, company, role, agent or calling service is
  named in its code, its documents, its answers or its tests; only `relations.toml` names the units its
  design lets call it. A space is named by an opaque key the call hands and nothing else: the caller
  judges whose space is whose, and what a file's line keys mean is the caller's reading. A request to branch
  on what a key stands for is a feature of the caller, not of this store.
- **No value ever leaves.** No route answers a value, no log line carries one, and no refusal repeats a
  name or a key it was about. A change that would answer bytes of a file back to a caller is refused at
  review, however convenient the caller finds it.
- **Only documented APIs.** The store meets another unit only through a contract that unit's documents state,
  and offers others only what `docs/api.md` states.
- **References run one way.** A caller depends on the store, never the store on a caller.
- **Dependencies:** crates from the registry pinned in the manifest, and among other repositories only the
  base libraries `bmo-app-transport`, whose road reaches a same-host service by its socket, `bmo-chain`,
  the account service's client, and, for the tests alone, `bmo-app-testing`: nothing else by path out of the
  repository and nothing by git. The testbed's `dependencies` check holds the base libraries.
- **No lookup table standing in for polymorphism.** A value that differs per member belongs to that member;
  here that means a key's meaning, a file's kind and a space's holders all belong to the caller.
- **No hand-written parser for a general format.** TOML, JSON, base64, command lines and percent-encoding are
  read by a maintained library. The one thing read by hand is the shape of a `KEY=VALUE` line, which is this
  store's own reading of its files.
- **The file is the store.** No database, no index and no second copy of a value stands beside the folder:
  the files a deployment had before the service came are the files it has after, where they stood.

## Language

- Everything in this repository is English: code, comments, strings, tests, documents, commit messages and
  branch names. No Korean in code or tests; the testbed's `korean` check holds this. The README's
  translations are the only non-English files.
- What the service answers is an English sentence for a person, or a status and a kebab-case code for a
  machine. Words a person reads in another language are the web console's language packs.
- No personal data: no user names, home directories, machine names or names of any agent. Names the service
  needs at runtime come from its deployment's environment or arguments, never from the code. The testbed's
  `personal-data` check holds this over every tracked file, and `docs/PERSONAL-DATA.md` states the rule and
  the values it allows.

## Layout

- One Cargo package at the root, its library holding the store, the routes, the client and the OpenAPI
  document and its one binary serving them and standing at a terminal; no other build tool's manifest, and
  no directory named after its parent. The testbed's `layout` check holds the README's
  folder table and the package's shape.
- Every test lives in `tests/`, in the one harness `tests/main.rs`, never beside the code it tests.

## The stages of a change

1. **Writing:** the only check is `cargo check --workspace --all-targets`.
2. **Review:** read the whole diff against the document governing it, then `cargo fmt --all --check` and
   `cargo clippy --workspace --all-targets -- -D warnings`.
3. **Verification:** the tests the change reaches, then `cargo test --workspace` once, output written to a
   file and the file read.

A change is not done before stage 3 has passed. `docs/openapi.json` is written again with
`cargo run --example openapi > docs/openapi.json` whenever a type or a route moves, and a test holds the two
together.
