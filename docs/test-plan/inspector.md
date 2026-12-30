# See an entity and why its values are what they are

| Condition | Case | Status | Test |
| --- | --- | --- | --- |
| N | Open an entity, read a value and its sources, follow a link | covered | `apps/e2e/tests/inspector.spec.ts` |
| N | See how the members of a group differ on a bar, what only a part of them has, and why it splits or not | covered | e2e, `view/movement/tests.rs`, `split.test.ts` |
| B | A value brought back within its limits | covered | `crates/sim/src/region/tests.rs` |
| B | A place shows only the properties of its type | covered | e2e |
| B | An entity with no home | covered | `reasons.test.ts` |
| I | A search with no result | covered | e2e |
| I | An unreadable request, an unknown entity, a request too long | covered | `apps/server/src/socket/tests.rs` |
| P | Server gone: what was shown stays, with its day | covered | e2e |
| P | Database down or save damaged: the server does not start | covered | `crates/store/tests` |
| X | Retry after the server went away | covered | e2e |
| C | Several tabs | by construction: one world, one pace | |
| E | Page and server of different versions | covered | e2e |
| E | Narrow window: the columns stack | manual | |
| S | A page of another site cannot read the world | covered | `socket/tests.rs` |
| B | Two links that push alike are told apart, a cancelled effect names what cancels it | covered | `movement.test.ts`, `view/movement/tests.rs` |
| B | A long curve: only the names and days that have room are written | covered | `movement.test.ts` |
| N | A push that wore out or got worse says by how much, and the sum still gives the target | covered | `movement.test.ts`, `view/movement/tests.rs` |
| N | A weak cause moves a bar slower than a strong one, and will changes the pace | covered | `scenarios/speed.rs`, `region/values/pace/tests.rs`, `view/movement/tests.rs`, `scenarios/settings.rs` |
| B | A wider bar and a fifth level written in the files are followed | covered | `scenarios/step_2.rs`, `catalog/tests.rs` |
| N | A link that only worsens one way does not amplify the other | covered | `scenarios/wear.rs` |
| N | A second bite only raises the degree and keeps the first biter | covered | `region/acts/events/tests.rs` |
| N | A gradual link rises little by little between levels | covered | `region/values/push/tests.rs`, settings |
| N | A crisis comes at a risk that grows with a value and that the person sways | covered | `scenarios/risk.rs`, `region/acts/events/tests.rs` |
| N | A crisis names whoever pushed the hardest from outside, or nobody | covered | `scenarios/aim.rs` |
| N | An act done again and again is felt less, and comes back when it stops | covered | `scenarios/habit.rs`, `region/acts/habit/tests.rs` |
| N | Only an act that aims names a target; a place is blamed on its author for a time | covered | `scenarios/aim.rs`, settings |
| N | See the map of a system, its zones, trips by the way they take, ships at rest and who is aboard, and open what is clicked | covered | e2e, `view/map/tests.rs`, `map-layout.test.ts`, `map-labels.test.ts` |
| B | A walk within one body is not drawn; a system the world lacks shows no map | covered | `view/map/tests.rs` |
