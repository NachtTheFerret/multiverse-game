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

## Adding a rule

- Move goods only through the ledger, with a named source or sink.
- If it adds goods to a place, call `wake` for that place.
- Never retry on a timer: wait in the place and be woken.
