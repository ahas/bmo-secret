# Personal data

The repository holds nothing that belongs to a person, a machine or a network. A value that differs by
deployment belongs to that deployment's environment or arguments, and the repository keeps only a neutral
example. For a secret store the rule is doubly plain: no secret value, no secret name that is anyone's own,
and no space key of a real deployment stands in any file.

## What the repository may not hold

- A person's name, handle, account id or display name.
- A mail address.
- A telephone number.
- A home directory path of an account.
- A host name, a domain name or a machine name.
- A device, a network address or another detail of a network.
- A company's or an organisation unit's name.
- A secret: a token, a key, a password, a credential or its shape, and the name one stands under.
- A line of a real conversation.

## Where the rule applies

- Code, comments and strings.
- Documents and the README, in every language it is kept in.
- Test fixtures and examples.
- Commit messages, branch names and tags.
- Anything published from the repository.

## What goes in its place

- A value the service needs at runtime comes from its deployment's environment, its arguments or its settings
  file, never from the code.
- An example is neutral: a role such as `tester`, an address reserved for documentation such as `example.org`,
  a space key that names nobody (`users/7`, `units/3`), a secret name that is a shape and not a thing
  (`card.token`), and a value that is a test's own word (`test-token`).
- A person, a machine, a unit or a secret is named by its role, never by the name it carries.
- The paths the repository does name are its own: where its release, its settings and its token file stand,
  written with `~` or the service manager's `%h`, and the loopback address it binds.

## The values the repository allows

- Its own data root and deploy paths: `~/.local/share/bmo-secret`, its `data/settings.toml`, and the
  deployment's folder of files by the name the deployment gives it.
- Its own port `127.0.0.1:3242`, the loopback address being no network of anyone's.
- The test words above, which stand nowhere.

## The check

The testbed's `personal-data` check, which the declaration enables, reads every file git tracks or would
track, a line at a time, for the forms the policy names, and says the file, the line and the kind — never the
value.
