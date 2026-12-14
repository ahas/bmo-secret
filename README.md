**English** | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md)

# bmo-secret

The secret store. A deployment keeps its secrets as files in one folder, and every unit reads the one it
needs by its name; this service is the one hand allowed to write into that folder on a call's word. It
keeps one space per opaque owner key and no organisation of any kind: whoever holds the bearer token names a
space and the store opens the folder of that key, and what the key means — whose it is, who may use it —
belongs to the caller. A value is written and never read back over HTTP: a route answers a name, its size,
its time and the keys of its lines. The one unit it calls is the account service its settings name; where they
name none it stands alone.

## Layout

| Folder | Holds |
|---|---|
| `src/` | The service package: the store, its routes, its client, its OpenAPI document and the binary that serves them and is the command at a terminal |
| `examples/` | The program that prints the OpenAPI document the repository keeps |
| `tests/` | The repository checks and the service's tests |
| `deploy/` | The service's systemd user unit, which a deployment links from the deploy tree |
| `docs/` | The canonical statements of what the service does, and its OpenAPI document |

At the root stand the package's Cargo manifest, the version, `testbed.toml`, `install.toml`,
`rustfmt.toml`, `CLAUDE.md` and the MIT licence in `LICENSE`.

## Documents

| Document | States |
|---|---|
| `docs/api.md` | The boundary: the wire format, the spaces, the routes, the codes, the binary's commands and the deployed service |
| `docs/openapi.json` | The contract as an OpenAPI 3.1 document, written from the code |
| `docs/store.md` | The folder of files: what stands where, the space keys, the names, the modes, the write and what is read of a file |
| `docs/PERSONAL-DATA.md` | The personal data no file of the repository may hold, what goes in its place, and the check that reads every file for it |

## Version

- **The version is the set's,** read off the git tag when a build is made; the manifest's version is a
  placeholder that never moves.
- **How it is read and answered** is stated in `docs/api.md`, 「Versioning」.

## Commands

```sh
cargo check --workspace --all-targets
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --example openapi > docs/openapi.json
```

## Standing alone

The service needs three things and nothing else: the folder to keep, the address to answer on and the token
to take.

```sh
bmo-secret --listen 127.0.0.1:3242 --dir ./env --token-file ./token
bmo-secret ls                        # the names a space holds, and when each last changed
bmo-secret put card.token            # one value, asked with nothing echoed
bmo-secret rm card.token             # taken away, its value kept as `card.token.previous`
```

Where the release's `settings.toml` stands beside the binary, as a deployment leaves it, no argument is
needed and the same three commands reach the running service.
