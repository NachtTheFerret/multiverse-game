# 0024. A place remembers its last large move

Date: 2026-12-29. Status: accepted. Approved by the owner on 2026-12-29 (#122). Revises 0021.

## Context

The author of a place was read from the last fact that moved the value. One small act a year by
each inhabitant made the world forget who was to blame in nearly half of the cases.

## Decision

```mermaid
flowchart TB
  A["An act moves a value of a place for good"] --> Q{"Did it really move<br/>by a level or more?"}
  Q -- "no" --> K["What the place remembers stays"]
  Q -- "yes" --> R["The place remembers, for that value:<br/>who, when and which way"]
  R -. "a crisis the place pushes" .-> T["Aimed at that one, if it is the way<br/>it pushes and recent enough"]
```

- One row for each place and value, saved in the region. The photo goes to version 23.
- What is compared is the change of the value, not the figure the act announces.

## Rejected

- Adding up who moved what: many small moves of one person would count. Left to grudges (#115).

## Consequences

- A move cut short by a bound or worn by habit may name nobody.
