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
answers each `watch` with a `snapshot` or a `refused`, and sends a new `snapshot` each time the
world changes. It reads the world once, at start: stop it before an import. One left running is refused at its
next save.

A `watch` may also name a system: the snapshot then holds its map, positions read from `sim`,
which the page places, not to scale.

The curves of the inspector come from what the server noted since it started: it keeps each
change of each value in memory, 400 at most per value. This fits a trial world, not a large one.

## Time

Days go by on the server, at the pace a browser asks with `set_pace` (`paused`, `fast` a day a
second, `faster` ten a second, `game` a year a week), or one at a time with `step`. The server
starts paused. A day of the game pace lasts `GAME_DAY_SECONDS` seconds (1662).

A world at rest is saved after each day; a running one every few seconds, when paused and on
Ctrl-C. A day that cannot be computed or saved stops time and is answered `day_failed`; one
that stopped halfway is never saved, and a restart goes back to the last save.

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
