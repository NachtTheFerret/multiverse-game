# Architecture

One Rust program runs the world, the browser only displays what it receives. See
[ADR 0001](../decisions/0001-monorepo-layout.md).

```mermaid
flowchart LR
  lab["apps/lab"] --> sim["crates/sim"]
  lab --> content["crates/content"]
  server["apps/server"] --> sim
  server --> content
  server --> protocol["crates/protocol"]
  server --> store["crates/store"]
  store --> content
  store --> sim
  content --> sim
  protocol --> sim
  web["apps/web"] -. generated types .-> protocol
```

## Messages

One WebSocket (`ws://127.0.0.1:4000/ws`, this machine only), JSON messages written in
`crates/protocol`; the browser types are generated from them. The server says `hello`, then
answers each `watch` with a `snapshot` or a `refused`. It reads the world once, at start: restart
it after an import.

| Folder            | Role                                              | Stage |
| ----------------- | ------------------------------------------------- | ----- |
| `crates/sim`      | Every rule of the world, deterministic, no I/O    | 1     |
| `crates/content`  | Loads and checks the data files                   | 1     |
| `crates/store`    | PostgreSQL: the catalogue, later players, orders  | 1     |
| `apps/lab`        | Runs worlds at accelerated speed and reports      | 1     |
| `crates/protocol` | Messages between server and browser               | 2     |
| `apps/server`     | Runs the live world, serves players               | 2     |
| `apps/web`        | Browser app                                       | 2     |
| `content/`        | Game data files                                  |       |
| `packages/`       | Shared TypeScript                                 |       |
| `tooling/`        | Shared configuration                              |       |
| `scripts/`        | Repository scripts (git hooks)                    |       |
