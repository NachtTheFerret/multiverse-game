# 0022. One gets used to an act done again and again

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A vigil every few days calmed a district for ever: each one had its full effect. The owner chose
that habit applies to repeated acts as it does to causes that go on.

## Decision

```mermaid
flowchart TB
  A["An act happens"] --> Q{"Does this action wear?<br/>(set on each action)"}
  Q -- "no" --> F["Full effect, as before"]
  Q -- "yes" --> H["The person has a count for this act,<br/>half forgotten after the days to recover"]
  H --> E["Effect felt<br/>100 % the first time,<br/>less and less when close together"]
  E --> V["The value changes by that much,<br/>then comes back as before"]
  E --> N["Count + 1, up to the most,<br/>written with the day: nothing between two acts"]
  N -. "next act" .-> H
```

- The count is kept by entity, act and property changed: two properties of one act may wear apart.
- The photo goes to version 21.
- The trial content has no act that wears yet: its figures are set with the balancing (#120).

## Rejected

- A count for the place: a newcomer would feel as little as the one who was there every time.

## Consequences

- One small row for each entity, act and property it gets used to.
- A group will have one count per act, with groups.
- The screen does not say yet how much was felt (#118).
- Since the balancing of 2026-12-29 (#120), the trial vigil wears.
