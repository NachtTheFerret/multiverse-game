# 0032. One line for ways and passages

Date: 2026-12-30. Status: accepted by the owner (diagram approved the same day).

## Context

A passage had a real line, with patience. A full way only counted: it gave each the next turn
when ordered to leave, took it out of its place at once, waited for ever, and let it go even on a
way shut meanwhile.

## Decision

One brick (`sim/src/line.rs`) serves both, and anything later that lets only so many in.

```mermaid
flowchart LR
    ask[Asks to enter] --> turn{"Turn within its patience?"}
    turn -->|no| stay[Another way, or stays]
    turn -->|yes| door[Waits at the door, in its place; may give up]
    door --> check{"Way still open at its turn?"}
    check -->|yes| go[Leaves]
    check -->|no| stay
```

- A way has one line for both directions, a passage one for each, as before.
- Lines of ways are served each day, each entry at the date of its turn. Only the head of a line
  is read.
- The patience of one who waits at a way is fixed when it joins. The region keeps the `[transit]`
  settings of the world for that.

## Consequences

- Saves of version 47 are refused.
- A waiting ship is where it was: it meets those at the door, and the map shows it at rest.
- Ordering a trip over a full way gives the date of its turn, not of its arrival.

## Left for later

Who goes first at a way needs an owner of ways (stage 5). Another way round needs routes through
several ways (#174). The line at a passage still reads all of it at each order.
