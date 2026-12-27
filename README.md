# multiverse-game

Multiplayer simulation game played in the browser. Working title.

Rust for the simulation and the server, TypeScript for the browser app.
Early stage: the world has a clock, events, repeatable chance, photos and accounts, but no game
content yet. Run `just proof` to check that it replays identically, and `just accounts` to check
that money and goods always add up.

## Getting started

Requires [rustup](https://rustup.rs), Node 22.18+, [pnpm](https://pnpm.io) and
[just](https://just.systems).

```sh
pnpm install
just check
just proof
just accounts
```

## Documentation

- [Developer guide](docs/dev/README.md)
- [Architecture](docs/dev/architecture.md)
- [Decisions](docs/decisions/README.md)
- [Contributing](CONTRIBUTING.md)
