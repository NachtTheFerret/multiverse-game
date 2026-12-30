# Let the days go by and see what moves a value

| Condition | Case | Status | Test |
| --- | --- | --- | --- |
| N | One day, a pace, then pause; curve, pushes, facts | covered | e2e, `apps/server/src/live/tests.rs` |
| B | The same pace asked again, the oldest point of a long curve forgotten | covered | `live/tests.rs`, `movement/tests.rs` |
| I | An unreadable request | covered | `socket/tests.rs` |
| P | The world cannot be saved: time stops | covered | `live/tests.rs` |
| P | A day stopped halfway is never saved | covered | `live/tests.rs` |
| X | Stopped and started again: the same world, the curve starts over | covered | `live/tests.rs` |
| X | Ctrl-C while time runs saves the last days | manual | |
| C | Two tabs that ask for different paces: the last one wins for both | by construction | |
| E | Page and server of different versions | covered | e2e |
| S | A page of another site cannot change the pace | covered | `socket/tests.rs` |
| N | Trips leave the facts the world names: arrived, harmed, turned away | covered | `scenarios/trip_facts.rs` |
| N | Each captain draws their own way: a margin off zones, bowed to a side, the same on replay | covered | `region/travel/way/tests.rs`, `scenarios/settings.rs` |
| N | A full way has each wait at its door, within its patience, and asks the way again as it leaves | covered | `region/travel/trip/wait/tests.rs`, `scenarios/trips.rs` |
