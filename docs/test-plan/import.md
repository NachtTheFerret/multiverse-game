# Change the settings of an existing world

| Condition | Case | Status | Test |
| --- | --- | --- | --- |
| N | Change a row, a new version is kept, a moving value walks on | covered | `crates/store/tests/import.rs`, `scenarios/step_2.rs` |
| B | The same files again: nothing written | covered | `store/tests/import.rs` |
| I | Files that do not hold with what is stored | covered | `store/tests/import.rs` |
| I | Take away what the world uses | covered | `store/tests/import.rs`, `region/fit/tests.rs` |
| P | Database down | covered | `store/tests/import.rs` |
| X | An import that fails halfway | by construction: one transaction | |
| C | Two imports at once | covered | `store/tests/import.rs` |
| E | A database filled before versions were kept | manual | |
| S | Who may import | by construction: needs the database | |
