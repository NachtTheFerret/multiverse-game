# 0004. Places, machines and trips

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Goods must exist somewhere, come from limited deposits, and take time to change place. The owner
wants every movement to be visible in the world, of any vehicle or character.

## Decision

- A place belongs to a system, the future region of computation, and has fixed integer
  coordinates. A ship stays within one system. The stock of a place and the hold of a ship are accounts
  of the ledger, which joins the world and its photos (version 3).
- A deposit is a finite reserve. An extractor takes from it, cycle after cycle. A factory uses up
  its inputs when a batch starts and makes its output when it ends.
- No good changes place without a trip: two places and two dates. The position of the traveller is
  computed from them when asked, never step by step. The same trip will serve characters and
  ground vehicles.
- The duration of a trip is the distance over the speed of the ship. Its fuel is taken from the
  stock of the place it leaves, together with its cargo, or nothing is taken.
- An idle factory or ship is woken when goods reach its place. Nothing is retried in a loop.
- The files of `content/` are TOML, read with the `toml` crate and checked at load.
- Until characters decide, a ship goes back and forth with one good.

```mermaid
flowchart TB
  go["The owner runs the proof"] --> start["The world is born: places, limited deposits,<br/>machines and ships, read from files"]
  start --> mine["Belt: a machine extracts ore,<br/>the deposit goes down"]
  mine --> load["A ship loads the ore in its hold"]
  load --> fuel{"Enough fuel for the way?"}
  fuel -->|no| wait["It stays docked, nothing moves,<br/>it tries again later"]
  wait --> fuel
  fuel -->|yes| fly["A trip, the same for anything that moves:<br/>departure, arrival, dates"]
  fly --> smelt["Planet: it unloads, the smelter makes<br/>ore + fuel = metal, then it goes back"]
  smelt --> check{"Totals exact, cargo on its way included?"}
  check -->|yes| win["Proven"]
  check -->|no| fail["It is a bug: the program stops and says so"]
```

In the code, "it tries again later" is a wake-up when fuel arrives, not a retry.

## Rejected

- Moving a ship step by step: it costs time for nothing and ties the world to a display rate.
- Orbiting planets: trips would be harder to read for no rule that needs it yet. A trip can later
  aim at where its destination will be.
- One account per owner: nobody owns anything until companies exist.

## Consequences

- A trip is a straight line between two places.
- A cycle or a batch handles at most a million units, so that no total can overflow.
- A position is known for the present trip only; past trips are not kept.
- A ship leaves only with a full hold: the last units of an exhausted deposit stay in place.
- Crowds will be a second kind of movement (group, count, ends, period) beside the trip.
