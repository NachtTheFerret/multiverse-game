# Entities and values

A region (one star system) holds its entities and only what differs from their profiles
(`crates/sim/src/region.rs`). Nothing in a region points outside it.

## Which properties

An entity only has the properties of the type of its birth profile. The others are not resolved.

## The resting value

The first source that answers wins:

1. the entity's own resting value;
2. its birth profile, then the parents of that profile, without the root of the type;
3. the group or place it lives in (its own value, then its profiles without their root), then
   what that one lives in, and so on; a level whose type lacks the property answers nothing;
4. the root profile of its type, else zero.

The current value is the resting one unless the entity has its own, and is read within the
limits of its birth profile. Movement and effects come with step 2.

`Region::resolve` returns the value and the sources it asked. They are built on demand and
never stored.

## Tags

Birth profile (root first), then added profiles, then the entity's own changes. An added profile
changes tags, not values. `shows` and `masks` only matter once characters know things.
