# Developer guide

- [Architecture](architecture.md): the parts and how they depend on each other.
- [World time and replay](world-time.md): clock, events, chance and photos.
- [Content files](content.md): the format of the game data.
- [Entities and values](values.md): where the value of a property comes from.
- [Tests](tests.md): which ones exist and how to run them.
- [Decisions](../decisions/README.md): why things are as they are.
- [AGENTS.md](../../AGENTS.md): the rules. Read it before a first change.

## Set up

Install what the [README](../../README.md#getting-started) requires, then:

```sh
pnpm install   # also installs the git hooks
just db        # PostgreSQL, needs Docker; the tests use it
just check
```

## Commands

| Command            | What for                                   |
| ------------------ | ------------------------------------------ |
| `just check`       | Everything CI runs: before each pull request |
| `just check-rust`  | Format, clippy and Rust tests              |
| `just check-web`   | Format, lint, types and TypeScript tests   |
| `just db`          | Start the local database                   |
| `just import [folder]` | Import content files into the database |
| `just serve`       | Serve the imported world to the browser    |
| `just web`         | Open the inspector                         |
| `just e2e`         | Browser journeys                           |
| `just types`       | Rewrite the generated TypeScript types     |
| `just proof`       | Prove that a world replays identically     |
| `just lab <args>`  | Run the lab: `just lab proof`, or `just lab day` to time a day |
| `just compare <before> <after> [years] [seeds]` | Compare two folders of content |
| `pnpm format`      | Format TypeScript and JSON                 |
| `cargo fmt --all`  | Format Rust                                |
