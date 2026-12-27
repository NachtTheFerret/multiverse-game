# 0001. Monorepo layout

Date: 2026-12-27. Status: accepted, built as empty shells.

## Context

One developer, a Rust simulation and a TypeScript browser app that share message types.

## Decision

- One repository holding a Cargo workspace and a pnpm workspace side by side.
- `apps/` holds what you run, `crates/` Rust libraries, `packages/` shared TypeScript.
- `sim` depends on nothing in the repository, so the lab and the server run the same rules.
- The server is one program, not several services.
- `just check` is the single verification command.

```mermaid
flowchart LR
  lab["apps/lab"] --> sim["crates/sim"]
  lab --> content["crates/content"]
  server["apps/server"] --> sim
  server --> content
  server --> protocol["crates/protocol"]
  content --> sim
  protocol --> sim
  web["apps/web"] -. generated types .-> protocol
```

Arrows mean "uses". The roles of the folders are in [the architecture page](../dev/architecture.md).

## Rejected

- One repository per part: a message change would need two coordinated pull requests.
- A single Rust crate with modules: nothing would stop the rules from reaching the network.
- A monorepo build tool (Nx, Turborepo): nothing to orchestrate yet.

## Consequences

The names of the folders are cheap to change today and expensive once the code grows.
