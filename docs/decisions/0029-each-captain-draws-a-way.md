# 0029. Each captain draws their own way

Status: accepted, approved by the owner on 2026-12-30.

## Context

A trip bent one single curve to one side. It took long detours, grazed zones, could not weave
through a field, and every ship drew the same line.

## Decision

With `[rules] ways`, a way is planned per captain:

```mermaid
flowchart LR
  zones["zones widened by the captain's margin"] --> short["shortest way over their corners"]
  short --> bend["bowed to a side, bent into one supple line"]
  bend --> check{"clear of moving zones and gentle?"}
  check -- yes --> trip["the trip"]
  check -- no --> less["less margin, no bow"] --> short
  check -- never --> curve["the single curve of before"]
```

Round one zone the way is one curve: a captain bows outwards there, never against the zone.

So that ships differ in shape and not only in distance, the captain also draws where the bow is
strongest, which side of an obstacle they like and how long the line is bent (approved by the
owner on 2026-12-30).

The captain is drawn from the ship and the date of departure, so a world replays the same. Only
whole numbers are used.

## Consequences

- Zones are planned where they are about when the ship gets there, then checked where they are.
- To keep planning light, the date of arrival is aimed (plan, take the date the way asks for,
  again) instead of searched, the line is bent in plain 64-bit numbers, and only the zones near
  it are looked at. Over 100 departures in the trial world, in release: 16 ms each with its one
  zone, 87 ms with 50 zones, 1.25 s with 200. A field is meant to be one zone, not its rocks.
- Without `ways`, nothing changes.
