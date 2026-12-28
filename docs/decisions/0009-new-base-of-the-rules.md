# 0009. The rules are rebuilt on a new base

Date: 2026-12-28. Status: proposed. The choices below were approved in writing by the owner on 2026-12-28; the diagram waits for approval.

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
- PostgreSQL from the first step for the catalogue, players, orders and the list of photos, as
  multiplayer will need it. The living world stays in memory and is saved as photos.
- React and Vite for the screens.
- Build in this order: measures and clean-up; entities and inspector; effects; places and trips;
  play; goods, people and crowds; knowledge, organisations, economy and law; online; trades.
  Each step starts with its diagram and ends with a proof the owner runs.

```mermaid
flowchart TB
  subgraph before["The prototype today"]
    kept["Kept: time, queue, chance, photos, replay"]
    gone["Removed: accounts, goods and trips, inhabitants, companies and markets, content files"]
  end
  gone --> tag["Git tag stage1-prototype"]
  subgraph after["The new base, built step by step"]
    files["Trial content files"] -->|imported| db[("PostgreSQL: catalogue, players, orders, list of photos")]
    db --> world["The living world, in memory"]
    world -->|saved as| photos["Photos, one per system"]
    world --> server["Server"] --> screens["Screens: React and Vite"]
    screens -->|orders| server
  end
  kept --> world
```

## Rejected

- Adapting the old rules one by one: each would keep its own types beside the common model.
- Keeping the old code beside the new: two sources of truth, both to be compiled and tested.
- SQLite: simpler at first, but to be migrated for multiplayer.
- Svelte or Vue for the screens: React is preferred.

## Consequences

- The world holds no game rule until step 2. Only the placeholder pulse moves it.
- The photo version rises to 13. No world is kept, so there is nothing to convert.
- `crates/content` is empty until step 1.
