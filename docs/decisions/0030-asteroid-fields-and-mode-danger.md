# 0030. A field of rocks is one zone, and a mode may multiply danger

Status: accepted (approved by the owner on 2026-12-30).

## Context

Asteroid fields must be open to large ships but risky: several collisions, far worse on a rock too
large, and more dangerous still in cruise. Following rocks one by one costs far too much.

## Decision

```mermaid
flowchart LR
  field["zone with a mean rock size"] --> strikes["strikes a day: 1 + ship size / rock size"]
  strikes --> draw["each strike draws a rock, up to twice the mean"]
  draw -->|no larger than the ship| effect["effect of the zone"]
  draw -->|larger than the ship| crush["heavier effect"]
  mode["mode: danger multiplied by n"] --> strikes
```

A zone gets `rock` and `crush`; a mode gets `danger` (1 is the ordinary way). The size is the
docking size. A ship is noted harmed once for each collision, so that acts add up; an effect worn
twice is still one. A captain weighs a zone's danger times its strikes and the mode's multiplier.

## Consequences

- Nothing changes for a zone without `rock`.
- A field costs no more to travel than any zone.
- Where the straight line meets what the ordinary way takes and a mode goes round, a ship also
  tries leaving that mode across it, and takes the quicker of going round and going through.
- Pushing small rocks aside is a later step (#247).
