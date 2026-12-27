# World time and replay

Decision: [ADR 0002](../decisions/0002-world-time-and-replay.md).

| File (`crates/sim/src`) | Role                                                |
| ----------------------- | --------------------------------------------------- |
| `time.rs`               | A date in seconds, its year and day                 |
| `queue.rs`              | Events to come, earliest first                      |
| `random.rs`             | All chance, one stream per rule                     |
| `world.rs`              | The clock, the queue and chance, run up to a date   |
| `photo.rs`              | Save a world as bytes, load it, take its fingerprint |

## Proof

```sh
just proof          # seed 42, 100 years
just lab proof 7    # another seed
```

The lab runs the world in one go, then again with a stop halfway, where it writes the photo to
`target/lab/halfway.photo` and reloads it. Both fingerprints must be equal.

## Adding a rule

- Add an event, and apply it in `World`.
- Give the rule its own `Stream`, with a number never used before.
- Raise the photo version when the shape of the world changes.
