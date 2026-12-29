# World time and replay

Decision: [ADR 0002](../decisions/0002-world-time-and-replay.md).

| File (`crates/sim/src`) | Role                                                |
| ----------------------- | --------------------------------------------------- |
| `time.rs`               | A date in seconds, its year and day                 |
| `queue.rs`              | Events to come, earliest first                      |
| `random.rs`             | All chance, one stream per rule                     |
| `world.rs`              | The clock, the queue and chance, run up to a date   |
| `photo.rs`              | World as bytes: one photo for the clock and events, one per region |

## Proof

```sh
just proof          # seed 42, 100 years
just lab proof 7    # another seed
```

The lab runs the trial world in one go, then again with a stop halfway, where it writes the
photos to `target/lab/halfway/` and reloads them. Both fingerprints must be equal.

## Saving

`crates/store` saves a world as a pass: the clock and events, then every region that changed, one
file each in `PHOTO_DIR`, named after its content. The pass is recorded in the `backup` table in
one transaction, so a crash leaves the previous pass whole. A damaged or missing file refuses
the load. What is between two regions (`World::send`) is in none of them: it is written with the
events, in the part every pass writes. Old passes are not deleted yet.

## Adding a rule

- Add an event, and apply it in `World`.
- Give the rule its own `Stream`, with a number never used before.
- Raise the photo version when the shape of the world changes.
