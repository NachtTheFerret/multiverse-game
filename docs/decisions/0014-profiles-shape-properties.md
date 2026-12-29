# 0014. Profiles give and take away properties

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

Step 1 fixed the properties of an entity by the type of its birth profile (0010), and only let a
profile of the same type be added. The decisions already taken ask for more: a race can fly or
never be hungry, and a state, an object or a curse can be put on anything.

## Decision

```mermaid
flowchart TB
  type["List of the type"] --> birth["Birth profile and its parents: give or take away"]
  put["A profile is put on an entity"] --> family{"Is there an added profile of its family?"}
  family -->|no| added["It is added"]
  family -->|yes| replaced["It replaces it, the birth profile stays"]
  birth --> later["Added profiles, of any type: give or take away, the last one wins"]
  added --> later
  replaced --> later
  later --> properties["Properties of the entity"]
```

- A value rule of a profile says `has`: the profile gives the property or takes it away.
- A property given after birth takes its starting value and limits from the profile that gives
  it, after the entity's own value and its birth profile.
- An added profile brings its parents, and the root of its type when that type is not the one
  of the birth profile: the defaults of a curse or an object apply with it.
- With several profiles giving a property, the last one gives its value and limits.
- An added profile keeps who put it (`origin_id`), an own tag keeps who wrote it (`cause_id`).

## Rejected

- One list of properties per type only: a new list for every race.
- A separate table of additions and removals: the value rules of a profile already name the
  property.

## Consequences

- The properties of an entity are no longer known from its birth alone: they depend on what was
  added to it.
- A value the entity has of its own stays stored when the property is taken away, and counts
  again if the property comes back.
- Saves of the previous version are refused.
