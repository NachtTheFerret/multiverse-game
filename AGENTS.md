# AGENTS.md

Monorepo of a multiplayer simulation game (working title): a Rust simulation and server, a
TypeScript browser app. Early stage: structure only. Decisions: `docs/decisions/`. Developer
guide: `docs/dev/`.

## Map

- `apps/lab` (Rust) runs worlds at accelerated speed and reports on them.
- `apps/server` (Rust) runs the live world and serves the players. Stage 2.
- `apps/web` (TypeScript) the browser app. Displays and sends orders. Stage 2.
- `crates/sim` every rule of the world. Deterministic, no I/O, no dependency on this repository.
- `crates/content` loads and checks the files of `content/`.
- `crates/store` PostgreSQL. Its tests need a database: `just db`.
- `crates/protocol` server <-> browser messages; the TypeScript types are generated from it.
- `packages/*` shared TypeScript. `tooling/*` shared configuration. `scripts/` repository scripts.

## Commands

- Full check, as in CI: `just check`. Run it before finishing; a task is not done while it fails.
- `just proof` checks the replay, `just lab <command>` runs the lab. `pnpm format` and `cargo fmt --all` fix formatting.

## Rules

- Everything in English: code, comments, commits, pull requests, issues, documentation.
- This repository is public: no personal names or personal data.
- `crates/sim` has no network, file, database or real clock. The browser app computes no game rule.
- Never edit generated files: `.claude/` and, later, the generated TypeScript types.
- Secrets: never print, log or commit one. Only `.env.example` is committed.
- Never destroy data or history without asking: `git reset --hard`, `git push --force`, deleting
  a branch.

## Rust

- `rustfmt` with default settings. Clippy warnings fail the build; a disabled lint says why.
- The toolchain is pinned in `rust-toolchain.toml` and raised in a pull request of its own.
- One file per game rule, unit tests in a sibling file (`market.rs`, `market/tests.rs`). No `mod.rs`.
- Test names are sentences: `refuses_an_order_without_funds`. World-wide tests (replay, totals,
  bounds) live in the `tests/` folder of the crate.
- Expected failures return `Result` with a `thiserror` error per domain; an impossible state stops
  the program with a message. `expect` says why it cannot fail; no `unwrap` outside tests.
- No `unsafe`, no home-made macros, few abstractions. One type per notion (amount, quantity, id).
- One `///` line on each public item; elsewhere, comments say why.

## TypeScript

- Kebab-case files and folders; named exports only; no barrel `index.ts`.
- `type` over `interface`; no `any`, no `enum`; `as` only with a comment that justifies it.
- Data that does not come from our server is checked with Zod.
- A test sits beside the file it tests.

## Working method

- Stay in scope. A refactor changes no behavior and no test.
- Tests are the contract: never weaken one to make it pass. A fix starts with the failing test.
- Use cases and their eight conditions are listed in `docs/test-plan/`.
- A folder holds at most about 15 files; past that, group by domain, not by kind.
- Before a change to what a player sees, show the owner a mockup and wait for approval.
- Before a major technical decision (data model, API contract, structural dependency,
  infrastructure, anything hard to undo, a new system), show the owner a diagram and wait for
  approval. It stays in the decision record as a Mermaid block. No reply is not approval.
- Game content is not invented to fill a gap: ask.
- What is left for later gets an issue, linked in the pull request.

## Commits, branches and pull requests

- Conventional Commits, scoped by workspace (`feat(sim): …`, `fix(web): …`), subject under 72
  characters. `lefthook.yml` checks it.
- One branch per issue: `feature/<n>-<slug>`, `task/<n>-<slug>`, `bug/<n>-<slug>`; a few-line
  fix with no issue takes `task/<short-topic>`. No epic branch.
- Until a server is online, `main` is the only long-lived branch. Never push to it directly.
- One pull request closes one issue; past about 400 changed lines, split it.
- Fill the pull request template. A decision has its record in the same pull request.
- A pull request is reviewed by the `reviewer` agent, then merged once CI is green. A milestone
  closes only when the owner has run its proof.

## Agents

Shared agents and commands are in `.claude/`, generated from the owner's second brain: never edit
them here. Chain: designer (heavy UI only) → architect → coder → test-plan → doc-writer →
reviewer. Small correction: fixer → reviewer.
