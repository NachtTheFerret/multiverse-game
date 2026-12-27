# Developer guide

- [Architecture](architecture.md): the parts and how they depend on each other.
- [World time and replay](world-time.md): clock, events, chance and photos.
- [Accounts](accounts.md): money, goods, and how they are proven to add up.
- [Places, machines and trips](matter.md): deposits, factories, ships and positions.
- [Inhabitants](people.md): homes, posts, needs and decisions.
- [Economy](economy.md): money, companies and owners.
- [Tests](tests.md): which ones exist and how to run them.
- [Decisions](../decisions/README.md): why things are as they are.
- [AGENTS.md](../../AGENTS.md): the rules. Read it before a first change.

## Set up

Install rustup, Node 22.18+, pnpm and just, then:

```sh
pnpm install   # also installs the git hooks
just check
```

## Commands

| Command            | What for                                   |
| ------------------ | ------------------------------------------ |
| `just check`       | Everything CI runs: before each pull request |
| `just check-rust`  | Format, clippy and Rust tests              |
| `just check-web`   | Format, lint, types and TypeScript tests   |
| `just proof`       | Prove that a world replays identically     |
| `just accounts`    | Prove that the accounts add up             |
| `just matter`      | Prove that ore becomes metal on a planet   |
| `just people`      | Prove that inhabitants live a year         |
| `just changes`     | Prove that things can arrive and leave     |
| `just market`      | Prove that a shortage travels: fails today |
| `just decade`      | Ten years with money; checks totals only   |
| `just lab <args>`  | Run the lab, for example `just lab proof`  |
| `pnpm format`      | Format TypeScript and JSON                 |
| `cargo fmt --all`  | Format Rust                                |
