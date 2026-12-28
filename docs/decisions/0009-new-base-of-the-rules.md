# 0009. The rules are rebuilt on a new base

Date: 2026-12-28. Status: accepted. Order of work and choices approved by the owner on 2026-12-28.

## Context

The first prototype wrote its accounts, goods, inhabitants, companies and markets as Rust types
of their own. The design has since moved to one model for everything: entities that take their
values from profiles, and effects, links and triggers that are data. Almost none of the old
rules fit it.

## Decision

- Remove the rules of the prototype (`ledger`, `matter`, `people`, `economy`), their proofs and
  their content files. The tag `stage1-prototype` keeps them.
- Keep time, the event queue, chance, photos, the tests of replay and the tooling.
- This record replaces 0003 to 0008. 0001 (monorepo) and 0002 (time and replay) still hold.
- PostgreSQL from the first step for the catalogue, players, orders and the list of photos. The
  living world stays in memory and is saved as photos.
- React and Vite for the screens.
- Build in this order. Each step starts with its diagram and ends with a proof the owner runs.

```mermaid
flowchart LR
  s0["0. Measures, clean-up"] --> s1["1. Entities, inspector"] --> s2["2. Effects"]
  s2 --> s3["3. Places, trips"] --> s4["4. Play"] --> s5["5 to 7. Goods, people, crowds"]
  s5 --> s8["8 to 11. Knowledge, organisations, economy, law"] --> s12["12. Online"] --> s13["13. Trades"]
```

## Rejected

- Adapting the old rules one by one: each would keep its own types beside the common model.
- Keeping the old code beside the new: two sources of truth, both to be compiled and tested.

## Consequences

- The world holds no game rule until step 2. Only the placeholder pulse moves it.
- The photo version rises to 13. No world is kept, so there is nothing to convert.
- `crates/content` is empty until step 1.
