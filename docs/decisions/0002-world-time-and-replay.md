# 0002. World time, chance and photos

Date: 2026-12-27. Status: accepted. Diagram approved by the owner on 2026-12-27.

## Context

A world must replay identically, even after being stopped, and the same rules must run in real
time on a server and accelerated in the lab.

## Decision

- Time is a whole number of seconds since the birth of the world. A year is 364 days.
- Events wait in a queue ordered by date, then by scheduling order. The clock jumps from one to
  the next.
- Chance comes from a named generator (PCG32, `rand_pcg`), one stream per game rule. The draw
  below a bound is written in `sim`.
- A photo is a mark, a format version, a SHA-256 digest and the world in MessagePack with field
  names (`serde`, `rmp-serde`). The fingerprint of a world is the digest of that body.
- A photo that is damaged or of another version is refused: nothing is loaded from it.

```mermaid
flowchart TB
  you["The owner runs the proof"] --> start["A new world is born from a seed"]
  start --> next["Take the next event of the queue, ordered by date"]
  next --> apply["The clock jumps to its date, the rule applies and draws"]
  apply --> plan["It schedules the events that follow"]
  plan -->|end date not reached| next
  plan -->|halfway, or at the end| photo["Photo of the whole world: clock, queue, chance"]
  photo --> reload["Load the photo and go on"]
  reload --> check{"Same fingerprint as a run in one go?"}
  check -->|yes| ok["Proven"]
  check -->|no| ko["The proof fails and says so"]
  reload -->|damaged or other version| refused["Photo refused, nothing is loaded"]
```

## Rejected

- A single stream of chance: simpler, but any new rule would shift every later draw.
- The standard generators of `rand`: their results may change from one version to another.
- A loop that visits everything at each step: idle things would cost as much as busy ones.
- `bincode` for photos: unmaintained, and it copes badly with an added field.

## Consequences

- The world holds a placeholder event until the inhabitants exist. It is not game content.
- Changing the shape of the world raises the photo version. Converting old photos is not needed
  while no world is kept.
- Photos are not compressed yet.
