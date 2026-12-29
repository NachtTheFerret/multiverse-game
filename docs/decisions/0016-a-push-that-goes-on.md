# 0016. A push that goes on wears out or gets worse

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A link pushed as hard on its thousandth day as on its first. The owner wants each cause to wear
out on its own, to leave a little as long as it is there, to be woken by a related one, sometimes
to get worse, and the time it takes to depend on the person.

## Decision

```mermaid
flowchart TB
  A["A link pushes: military +40"] --> B["One number is kept for this entity and this link:<br/>how much of it they are used to"]
  B --> C{"In the long run,<br/>as the link says"}
  C -- wears out --> D["+40 is felt as +15"]
  C -- stays --> E["+25 stays +25"]
  C -- gets worse --> F["+10 is felt as +25"]
  D --> G{"Is another push of the same theme new?"}
  G -- yes --> H["It wakes the worn one a little"]
  G -- no --> I["Nothing more"]
```

- A link may say `days`, then `lasting` (percent left in the long run), `recover_days`, `theme`,
  and `days_property` with `days_with` (`shorter` or `longer`). Without `days`, nothing changes.
- Each day the habit goes towards the push by one part in `days`, in `recover_days` when the push
  drops. It is never rounded to nothing, so it arrives.
- Felt = push + (lasting - 100) % of the old part + what is woken. Only what was worn is woken,
  by `revive` percent of what is new in the other pushes of the theme on the same property that
  go the same way: one that soothes wakes nothing.
- `days` is divided or multiplied by the value of the property: a number against its reference, a
  bar by the factor of its segment, within `days_ratio`.
- The habit is in the region, so it is saved with the world, a million times finer than a value
  so that a push can take centuries. A world saved before loads; an older program would load a
  newer one and forget its habits.

Revised the same day, with the owner's approval: a link that gets worse says which of its pushes
do (`worsens`: `up`, `down` or `both`). Without it a calm that goes on fed itself and could hold
a district for a century. Wearing out applies either way. A catalogue stored before reads `both`.

## Rejected

- A date per cause: more to keep, and a summary computed week by week could not use it.
- A list of related pairs: a theme on the link says it once.

## Consequences

- One number more for each entity and each link that wears, and a little time each day.
- Raising `days` or `lasting` in the files acts on a living world from its next day.
