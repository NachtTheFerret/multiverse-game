# 0018. The shape of bars and the length of a year are settings

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A bar went from -100 to 100 with four levels on each side, and a year had 364 days, all written
in the code. The owner wants every value of the game to be a setting.

## Decision

```mermaid
flowchart LR
  A1["A bar goes from -100 to 100"] --> B1["rules.bar"]
  A2["Four levels on each side"] --> B2["rules.levels, as many as written;<br/>reactions and day factors follow"]
  A3["A year has 364 days"] --> B3["rules.days_per_year"]
  K["Kept in code: one beat a day,<br/>100 % as the most of a percentage"]
```

- Bounds hold for every bar of a world. A profile or an effect still narrows them for one bearer.
- `resistance` must lie past both bounds.
- Nothing reads a year yet: the setting is there for the calendar to come.

## Rejected

- Bounds by property: more to write, and the owner wants one common system of bars.

## Consequences

- The screen is given the bounds with each value.
- A content with other than four levels writes its `reactions` and `day_factors`, one per segment.
