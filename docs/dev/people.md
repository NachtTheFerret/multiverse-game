# Inhabitants

Decisions: [ADR 0005](../decisions/0005-inhabitants.md),
[ADR 0006](../decisions/0006-sources-of-needs.md),
[ADR 0007](../decisions/0007-arrivals-and-departures.md).

| File (`crates/sim/src`) | Role                                                |
| ----------------------- | --------------------------------------------------- |
| `people/setup.rs`       | Homes, posts and inhabitants of a new world, checks |
| `people/day.rs`         | What comes next when an activity ends               |
| `people/profile.rs`     | Needs, sources and how sources act together         |
| `people/sources.rs`     | Sources that start or stop during a life            |
| `people/needs.rs`       | How long each need has waited, who waits for goods  |
| `people.rs`             | The inhabitants and their housing                   |
| `people/hiring.rs`      | Who holds which post                                |
| `people/changes.rs`     | Inhabitants who arrive or leave, posts that close   |
| `matter/crew.rs`        | Machines that only run with their team              |
| `matter/changes.rs`     | Machines and ships that arrive or leave             |
| `world/changes.rs`      | The arrivals and departures a world accepts         |

`World::with_inhabitants` builds a world from a `Setup` and a `Population`. `World::people`
reads it; `longest_without` tells how long someone has gone without something.

## Content and proof

`content/people.toml` holds the inhabitants of the test system; `content::load_inhabited` reads
it with the rest.

```sh
just people          # seed 42, one year
just lab people 7    # another seed: other homes and other habits
just changes         # the same year with arrivals and departures, stopped and resumed
```

The lab checks every day that the totals are exact, that everyone has something planned and
that nobody has gone more than two days without water, food or sleep. It fails naming who.

## Adding a rule

- Teams are hired whole: a machine never runs with part of its crew.
- Ranks are never reused: mark what left, never erase it. Skip it where all are listed.
- Draw from `Stream::People`.
- A new source, or a new need satisfied in a known way, goes in `content/needs.toml`: no code.
- What is taken goes through the ledger, with the sink `Living`; whoever finds nothing waits
  in `waiting` and is served from `Matter`'s restocked places.
- `World::set_source` and `World::set_place_source` start and stop a source.
- The proof still allows two days without any need: a need wanted less often than that fails it
  (issue 23).
- Never add something that feeds or saves people out of nothing.
