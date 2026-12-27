# Places, machines and trips

Decision: [ADR 0004](../decisions/0004-matter-and-trips.md).

| File (`crates/sim/src/matter`) | Role                                               |
| ------------------------------ | -------------------------------------------------- |
| `setup.rs`                     | What a world is born with, and the checks on it    |
| `machine.rs`                   | Extraction from deposits, production by recipes    |
| `ship.rs`                      | Loading, leaving, arriving                         |
| `trip.rs`                      | Distance, duration, position at any date           |
| `../matter.rs`                 | The state, waking who waits, totals and positions  |

`World::with_matter` builds a world from a `Setup`. `World::matter` reads it; `Matter::check`
adds up the accounts and the deposits.

## Content and proof

`crates/content` reads `content/` (format in its README) into a `Setup` and refuses unknown
names and keys.

```sh
just matter          # seed 42, one year
just lab matter 7    # another seed: same figures, nothing is left to chance yet
```

The lab runs the world of `content/` day by day, checks the totals each day and reports the ore
dug, the metal made and where each ship is. `just proof` replays the same world.

## Adding a rule

- Move goods only through the ledger, with a named source or sink.
- If it adds goods to a place, call `wake` for that place.
- Never retry on a timer: wait in the place and be woken.

Machines and ships can also arrive and leave after birth: `matter/changes.rs`, decided in
[ADR 0007](../decisions/0007-arrivals-and-departures.md).
