# 0026. Who put an effect on a place is aimed at while it lasts

Date: 2026-12-29. Status: accepted. Approved by the owner on 2026-12-29.

## Context

A soldier who arms a district was never blamed: only a change for good kept its author. Laws and
wars will be effects too.

## Decision

```mermaid
flowchart LR
  A["An act puts an effect on a place"] --> K["The effect keeps who did it"]
  K --> C{"A crisis aimed at that place:<br/>does the effect still count and push that way?"}
  C -- "yes" --> P["Who put it, unless somebody moved<br/>the value for good since"]
  C -- "no" --> L["As before: a recent large move, else the place"]
```

An effect put without an act (by the content of a world) keeps nobody. Putting it again starts it
over, with the new author. `author_days` does not apply: the effect itself says how long.

## Consequences

- Photo version 25: a base saved before is recreated.
