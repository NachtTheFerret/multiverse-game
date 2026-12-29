# 0015. Settings of a living world change and are kept

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A stored row never changed: a new rule, property, effect, link or trigger meant deleting the
database and its history. The owner wants every setting to be changeable.

## Decision

```mermaid
flowchart TB
  A["1. The files are changed and imported"] --> B["2. They are compared with the database"]
  B --> C{"3. Does it all still hold,<br/>and is nothing used taken away?"}
  C -- no --> X["Refused: nothing is written, each problem is named"]
  C -- yes --> D["4. A new version of the settings,<br/>dated on the world (older ones kept)"]
  D --> E["5. The world goes on with it from the next day"]
  E --> F["A value at rest follows at once"]
  E --> G["A moving value keeps its point and walks to the new target"]
  E --> H["An effect or wait keeps its end, its strength follows"]
  E --> I["Past facts do not change"]
```

- A row is added or changed by the import. It is removed only with `--remove`; without it, a
  row the files no longer hold is kept and named.
- The name is the identity of a row: renaming is not a change. A name keeps its identifier
  across versions.
- `catalog_version` keeps each whole set of settings; each save records the one it was made
  under.
- An import that changes the settings saves the world in the same transaction: both are written
  or neither, and a server still running on the old ones is refused at its next save.
- The rows of an entity are its starting point, and an effect already running keeps its end.
- Older versions are read for their names and identifiers only, so a record can gain a field.
  Whatever replays them will have to give each new field a default.

## Rejected

- Versioned rows in each table: every query would pick a version, for a history read rarely.
- Changing rows without keeping the old ones: a past day could not be explained.

## Consequences

- Profiles stay fixed in game, but the files can change them between two runs.
- Settings only take effect when the server starts again.
