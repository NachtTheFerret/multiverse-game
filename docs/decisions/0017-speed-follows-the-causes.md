# 0017. A bar moves faster the stronger its causes

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

Every bar moved at the same pace, whatever pushed it: a small annoyance filled anger as fast as
a war. The owner wants the pace to follow the strength of the causes, and the person.

## Decision

```mermaid
flowchart LR
  A["Causes set the target"] --> B["Way left to the target"]
  B --> C["The day covers speed percent of it,<br/>never more than speed points"]
  P["A property of the person, such as will,<br/>one for rising and one for falling"] --> C
  C --> D["Slower far from zero, and after turning back<br/>again and again, as before"]
```

- Revised the same day, after an audit and without a new approval of the diagram, whose figures
  hold for bars that reach 100: the most points a day is in proportion to the furthest bound of
  `bar`, ten times `speed` for one that reaches 1000, a fifth of it for one that reaches 20.
- Bars and slow bars only: a number still moves by `speed` points. A step is never rounded to
  nothing, so a value arrives.
- The person's factor is the property against its reference, or its segment factor for a bar,
  within `speed_ratio`.
- A value within `arrived` points of its target counts as still. The last of the way is walked in
  tiny steps: without this a value tired by turning back would not rest for years, and so would
  not get its pace again.

## Rejected

- The speed multiplied by the sum of the pushes: with no cause, a value would never come back.

## Consequences

- Events come less often and returns take longer. Trial speeds are settings to tune.
- `speed` changes meaning for bars in every content file.
- The catalogue gains one column (`property.pacing`); a world saved before loads.
