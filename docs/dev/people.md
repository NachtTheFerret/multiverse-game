# Inhabitants

Decision: [ADR 0005](../decisions/0005-inhabitants.md).

| File (`crates/sim/src`) | Role                                                |
| ----------------------- | --------------------------------------------------- |
| `people/setup.rs`       | Homes, posts and inhabitants of a new world, checks |
| `people/day.rs`         | What comes next when an activity ends               |
| `people/needs.rs`       | Water, food, sleep and who waits for goods          |
| `people.rs`             | The inhabitants, their housing and hiring           |
| `matter/crew.rs`        | Machines that only run with their team              |

`World::with_inhabitants` builds a world from a `Setup` and a `Population`. `World::people`
reads it; `longest_without` tells how long someone has gone without something.

## Adding a rule

- Teams are hired whole: a machine never runs with part of its crew.
- Draw from `Stream::People`.
- A new need is taken through the ledger, with the sink `Living`; whoever finds nothing waits
  in `waiting` and is served from `Matter`'s restocked places.
- Never add something that feeds or saves people out of nothing.
