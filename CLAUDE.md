# Working in bmo-secret

These rules hold every change to this repository.

## The documents come first

- `docs/` is the canonical statement of what the service does; the code is one realisation of it. Before
  changing code, read the document covering that area: `docs/api.md` for the wire format, the spaces, the
  routes, the codes, the binary's commands and the deployed service, `docs/store.md` for the folder of files
  itself — what stands where, the space keys, the names, the modes, the write and what is read of a file —
  and `docs/PERSONAL-DATA.md` for the personal data no file may hold and the check that reads every file for
  it.
- A change that would make a document wrong or incomplete repairs the document first, stating what is true
  now, and the code is written to match. A change to the boundary repairs `docs/api.md` and moves `docs/openapi.json`
  in the same commit and moves no version (`docs/api.md`, 「Versioning」).
- A document states what is true now: no change history, no rationale told through an earlier design, no
  pasted source, signature or config fragment, and no file-and-line pins.

## Boundaries

- **It runs on its own.** Building, running and testing the store needs no context from another repository:
  no document, policy file or setting of another service, and no checkout beside it but the base's transport
  crate, whose road a call to a service standing on this machine travels.
- **It calls nothing.** No route, hook or background work reaches another unit: what it does, it does to its
  own folder.
- **It knows no caller and no organisation.** No person, unit, company, role, agent or calling service is
  named in its code, its documents, its answers or its tests, and it keeps no list of callers a new caller
  would have to be added to. A space is named by an opaque key the call hands and nothing else: the caller
  judges whose space is whose, and what a file's line keys mean is the caller's reading. A request to branch
  on what a key stands for is a feature of the caller, not of this store.
- **No value ever leaves.** No route answers a value, no log line carries one, and no refusal repeats a
  name or a key it was about. A change that would answer bytes of a file back to a caller is refused at
  review, however convenient the caller finds it.
- **Only documented APIs.** The store meets another unit only through a contract that unit's documents state,
  and offers others only what `docs/api.md` states.
- **References run one way.** A caller depends on the store, never the store on a caller.
- **Dependencies:** crates from the registry pinned in the manifest, and among other repositories only the
  base library `bmo-app-transport`, whose road reaches a same-host service by its socket: nothing else by
  path out of the repository and nothing by git. The dependency check in `tests/` holds this.
- **No lookup table standing in for polymorphism.** A value that differs per member belongs to that member;
  here that means a key's meaning, a file's kind and a space's holders all belong to the caller.
- **No hand-written parser for a general format.** TOML, JSON, base64, command lines and percent-encoding are
  read by a maintained library. The one thing read by hand is the shape of a `KEY=VALUE` line, which is this
  store's own reading of its files.
- **The file is the store.** No database, no index and no second copy of a value stands beside the folder:
  the files a deployment had before the service came are the files it has after, where they stood.

## Language

- Everything in this repository is English: code, comments, strings, tests, documents, commit messages and
  branch names. No Korean in code or tests; the Hangul check in `tests/` and the testbed's `korean` check
  hold this. The README's translations are the only non-English files, and the ledger names what each holds.
- What the service answers is an English sentence for a person, or a status and a kebab-case code for a
  machine. Words a person reads in another language are the web console's language packs.
- No personal data: no user names, home directories, machine names or names of any agent. Names the service
  needs at runtime come from its deployment's environment or arguments, never from the code. The testbed's
  `personal-data` check holds this over every tracked file, and `docs/PERSONAL-DATA.md` states the rule and
  the values it allows.

## Layout

- One Cargo package at the root, its library holding the store, the routes, the client and the OpenAPI
  document and its one binary serving them and standing at a terminal; no other build tool's manifest, and
  no directory named after its parent. The layout check in `tests/` holds these.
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
