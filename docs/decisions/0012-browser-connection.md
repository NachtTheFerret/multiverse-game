# 0012. The browser talks to the server over one WebSocket

Date: 2026-12-28. Status: accepted, with the step 1 design.

Changed on 2026-12-29: besides `watch`, the browser now sends `set_pace` and `step` ([ADR 0013](0013-effects-and-movement.md)).

## Context

The screens show a world that will change while they watch, and later send orders. There are no
accounts yet.

## Decision

- One WebSocket, JSON messages, served with `axum`.
- The messages are Rust types in `crates/protocol`; `ts-rs` generates the TypeScript ones, and a
  test fails when the committed file is out of date. Large numbers travel as text.
- Until accounts exist, the server listens on 127.0.0.1 only and refuses a page whose origin is
  another machine.

```mermaid
flowchart LR
  world["World in memory"] --> server["Server: computes each value and its reason"]
  server -->|"hello, snapshot, refused"| browser["Inspector"]
  browser -->|watch| server
```

## Rejected

- HTTP requests: the screens would have to poll once the world moves.
- A binary format: unreadable while developing, for a gain not needed yet.
- TypeScript types written by hand: they drift from the server.

## Consequences

Serving another machine needs accounts and TLS first.
