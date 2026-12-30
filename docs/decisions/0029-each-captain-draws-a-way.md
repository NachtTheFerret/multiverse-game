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
- Planning costs more: a few milliseconds with few zones, about 60 ms with 50 in the way,
  250 ms with 200, each time a date of arrival is tried. It has to come down before large fields.
- Without `ways`, nothing changes.
