# multiverse-game

Multiplayer simulation game played in the browser. Working title.

Rust for the simulation and the server, TypeScript for the browser app.
Early stage: the world has a clock, events, repeatable chance and photos, and no game rule yet:
the rules are being rebuilt on [a new base](docs/decisions/0009-new-base-of-the-rules.md). Run
`just proof` to check that a world replays identically.

## Getting started

Requires [rustup](https://rustup.rs), Node 22.18+, [pnpm](https://pnpm.io),
[just](https://just.systems) and [Docker](https://docs.docker.com/get-docker/), running, for the
database. On Windows, Rust also needs the Microsoft C++ build tools
([setup](https://rust-lang.github.io/rustup/installation/windows-msvc.html)).

```sh
pnpm install
just db
just check
just proof
```

## Documentation

- [Developer guide](docs/dev/README.md)
- [Architecture](docs/dev/architecture.md)
- [Decisions](docs/decisions/README.md)
- [Contributing](CONTRIBUTING.md)
