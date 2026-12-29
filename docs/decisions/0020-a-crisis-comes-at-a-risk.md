# 0020. A crisis comes at a risk

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

An act happened as soon as a value reached a bound, so everyone broke at the same value. The owner
wants the moment of a crisis to depend on the person.

## Decision

```mermaid
flowchart TB
  W["A value of the person"] --> R["Risk of the day<br/>nothing up to where it starts,<br/>then more and more"]
  S["A number of the person, named by the condition<br/>lowers or raises it"] --> R
  R --> T["Replayable draw<br/>same world, same day: same result"]
  T -- "no" --> W
  T -- "yes" --> C["The act happens"]
```

- A new test on a condition, beside `at_least` and `at_most`, for any property.
- The shape of the curve is a setting, 1 to 3, and 2 by default.
- The chance is counted in ten-thousandths a day: under one in ten thousand is none.
- The trial world's outburst uses it: from anger 50, up to 50 % a day at 100, less for a strong will.

## Rejected

- A random bound per person: the same person would always break at the same value.

## Consequences

- The bound stays for what must happen for sure.
- The screen draws where the risk starts, not the chance of the day (#113).
- Groups are not built: their share of members who break will come with them (#112).
- Who the crisis is aimed at is a change of its own (#111).
- Since the balancing of 2026-12-29, the trial outburst rises to 6 % a day at most, so that it
  happens less than three times a year.
