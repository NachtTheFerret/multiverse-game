# 0010. The base: entities, profiles and exact numbers

Date: 2026-12-28. Status: accepted. Diagram approved by the owner on 2026-12-28. The
properties of an entity are revised by 0014.

Changed on 2026-12-29: the inspector now also sets the pace of time and asks for a day, as [ADR 0013](0013-effects-and-movement.md) says.

## Context

Decision 0009 rebuilds the rules on one model: entities that take their values from profiles.
Every later table depends on how things are named, counted and saved.

## Decision

- An identifier is one 64-bit number: 24 bits for the region that created the thing, 40 bits for
  a counter of that region. It is never reused. A region is one star system.
- A property value is a 64-bit whole number of thousandths of a point. No rule uses decimals.
  A division rounds towards zero; shared people or goods give their remainders to the largest
  fractions, then to the smallest identifier.
- Outside the program, an identifier travels as text to the browser (a JSON number loses digits
  past 2^53) and as the same 64 bits in a PostgreSQL `bigint`.
- Profiles are written in trial files, checked, and stored in PostgreSQL. An import never changes
  a profile that already exists.
- The living world stays in memory. It is saved by region: only the regions that changed, what
  is travelling between them, and the rank of the last order taken into account. A damaged save
  is refused and the server does not start.
- The inspector reads the world through the server, and changes nothing.
- A profile type declares the properties that concern it (`profile_type_property`). Added on
  2026-12-28, approved by the owner, after a place showed the attributes of a character.

```mermaid
flowchart TB
  catalogue["Catalogue: each type lists its properties"] --> listed{"Is the property listed for the type?"}
  listed -->|no| none["It does not exist for the entity: not shown, not computed, refused in files"]
  listed -->|yes| sources["Own value, birth profile, where it lives, default of the type"]
```

```mermaid
flowchart TB
  file["The owner writes a profile in a trial file"] --> check{"Import: is the file correct?"}
  check -->|no| refused["Refused with the reason, nothing changes"]
  check -->|yes| db[("Database: the profiles")]
  db --> world["World in memory: entities and what differs from their profile"]
  world <--> save[("Spread save: changed regions only, mail between systems, last order taken")]
  save -.->|damaged| stop["Refused, the server does not start"]
  world --> server["Server: computes each value and its reason"]
  server -->|read only| inspector["Inspector in the browser"]
  inspector --> owner["The owner checks the values"]
```

## Rejected

- Random 128-bit identifiers: twice as large, and not reproducible by a replay.
- Floating-point values: two machines could disagree, and totals would drift.
- Saving the whole world at once: the pause measured in step 0 passed one second.

## Consequences

- Changing the split of an identifier or the unit of a value later means converting every save.
- Regions past 2^23 would be negative numbers in the database: harmless, as the bits are kept.
