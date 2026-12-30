# Change the settings of an existing world

| Condition | Case | Status | Test |
| --- | --- | --- | --- |
| N | Change a row, a new version is kept, a moving value walks on | covered | `crates/store/tests/import.rs`, `scenarios/step_2.rs` |
| B | The same files again: nothing written | covered | `store/tests/import.rs` |
| I | Files that do not hold with what is stored | covered | `store/tests/import.rs` |
| I | Take away what the world uses | covered | `store/tests/import.rs`, `region/ships/fit/tests.rs` |
| P | Database down | covered | `store/tests/import.rs` |
| X | An import that fails halfway | by construction: one transaction | |
| C | Two imports at once | covered | `store/tests/import.rs` |
| C | A server saves during an import: neither settings nor world written | covered | `store/tests/import.rs` |
| N | Every field of the files, changed under a living world | covered | `scenarios/settings.rs` |
| X | A replay across a change of version | not built (#95) | |
| E | A database filled before versions were kept | covered | `store/tests/import.rs` |
| S | Who may import | by construction: needs the database | |
