# 0023. Old facts are only counted

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29, with the balancing.

## Context

Every act that happened was kept in its region and saved with it, so a world grew for ever (#76).
Runs of a thousand years, which the balancing needs, cannot afford it.

## Decision

```mermaid
flowchart TB
  F["A fact: who, what, where, when"] --> A{"Older than the years kept?<br/>(10, a rule of the world)"}
  A -- "no" --> W["Kept one by one"]
  A -- "yes, on the first day of a year" --> K{"Act marked to keep,<br/>or still the last cause<br/>of a value or an act on its way?"}
  K -- "yes" --> W
  K -- "no" --> T["One total for each<br/>place, act and year"]
```

- `fact_years` is a rule of the world; `kept` is set on an act.
- The totals are saved in the region. The photo goes to version 22.
- A fact of a group counts as many times as members did it.

## Rejected

- Forgetting without totals: a report over a century could not say what happened.
- Keeping everything in the database only: the region would still have to load it to explain itself.

## Consequences

- The screens list recent facts and those kept, not the whole past.
- Totals cannot be turned back into facts.
- Totals still grow, slowly: one row for each place, act and year in which it was done.
- A kept fact may name, as its cause, one that was dropped. Nothing follows that link back.
- A total is filed under the year its facts were counted in, with the length of year of that day.
