# 0007. Arrivals and departures

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Everything was made at the birth of a world, and posts were filled only then. Markets and
generations need inhabitants, machines and ships to come and go.

## Decision

- Inhabitants, machines and ships can arrive and leave at any date. A refused change changes
  nothing.
- Ranks are never reused. The entry of what left stays, with the date, as its trace.
- Once a day, the posts a shift lacks are offered to those without one, all together or not at
  all. It completes ADR 0005: a team is still hired whole.
- What has been started ends, so that no good is lost: a batch or a cycle of a machine that is
  gone, and the trip of a ship, which delivers before it leaves.
- A newcomer takes a free bed of the place, born with every need satisfied.
- Nothing decides an arrival or a departure by itself yet.

```mermaid
flowchart TB
  go["The owner runs the proof: arrivals and departures<br/>happen along the way"]
  go --> arrive["Arrival: inhabitant, machine or ship"]
  go --> leave["Departure: inhabitant, machine or ship"]
  arrive --> ok{"Possible? Such as a free bed"}
  ok -->|no| refuse["Refused with its reason, the world does not change"]
  ok -->|yes| born["Gets a rank never reused"]
  leave --> free["Bed and post freed, goods returned to stock,<br/>coming events ignored"]
  free --> memory["Its trace stays in history"]
  free --> short["Team incomplete: the machine stops"]
  born --> hire["Every day, free posts are offered<br/>to those without work"]
  short --> hire
  hire --> totals["Totals stay exact and the world replays identically"]
```

## Rejected

- Erasing what left: ranks would be reused and its trace lost.
- Stopping a machine or a ship in the middle of its work: goods in progress would vanish.

## Consequences

- A world with inhabitants has one more event a day, and photos move to version 6.
- Places, deposits, recipes and homes are still made at birth only.
