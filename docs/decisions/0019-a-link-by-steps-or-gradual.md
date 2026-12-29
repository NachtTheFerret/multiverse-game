# 0019. A link acts by steps or little by little

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A bar that is the source of a link weighed whole levels only, so its push doubled from one point to
the next. The owner wants both: some causes push at once, others little by little.

## Decision

```mermaid
flowchart TB
  V["Value of the source"] --> M{"What the link says"}
  M -- "steps" --> A["whole levels:<br/>from 45 to 46 the push doubles at once"]
  M -- "gradual" --> B["it rises little by little<br/>between two levels"]
```

- `response` on a link, `steps` by default: a world stored before does not change.
- Gradual: one level in the middle of the first segment, two in the middle of the second, a straight
  line between and from zero. The last segment ends with the bar.
- It is not wearing out or getting worse: those depend on time, this on how strong the cause is.
- The reaction of the one pushed stays by segment.

## Rejected

- Gradual everywhere: the owner wants causes that trigger at once.
- Gradual instead of the memory of swings: on a test run only the two together nearly stopped the
  waves.

## Consequences

- One column more on a link.
- Between a bound and the middle above it a gradual link pushes less than by steps, and it already
  pushes under the first level.
- A gradual link pushes more than the same link by steps between a middle and the next bound, so
  its coefficient may need tuning. The trial content keeps steps.
- Since the balancing of 2026-12-29 (#109), one trial link is gradual: the anger caught from others.
