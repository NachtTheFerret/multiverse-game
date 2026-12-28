# 0011. PostgreSQL is reached through sqlx

Date: 2026-12-28. Status: accepted, with the step 1 design.

## Context

0009 puts PostgreSQL behind the catalogue from the first step. Rust needs a way to reach it.

## Decision

- `sqlx`, in `crates/store` only. No other crate speaks to the database.
- Queries are checked when they run, not when the program compiles: a build needs no database.
  Integration tests on a real database cover every query.
- Migrations are SQL files, embedded in the program and applied when it opens the database.
- No TLS: the database sits on the same machine. A database elsewhere would need it first.

## Rejected

- The `postgres` crate: synchronous and smaller, but without migrations or a pool.
- An object mapper (Diesel, SeaORM): tables mapped twice for a handful of queries.
- Queries checked at compile time: every build and editor would need a database.

## Consequences

- The server runs on the tokio runtime.
- `just check` needs PostgreSQL, locally (`just db`) and in CI.
