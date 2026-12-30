# Content files

Every `.toml` file of a folder is read as one content, but `objectives.toml`, which says what that
world should hold to (see [tests](tests.md)). Rows name each other, in any order.
An unknown field, an unknown name, a name used twice or limits that cannot hold refuse it all.
Numbers are whole points.

| Table | Fields |
| --- | --- |
| `[[property]]` | `name`, `kind` (`bar`, `slow_bar`, `number`), `carried_by` (`mind`, `body`), `min`, `max`, `speed`, `reference` (10 if absent), `rise_pace`, `fall_pace`, `splits_groups` (bars only, false if absent) |
| `[[tag]]` | `name` |
| `[[profile_type]]` | `name`, `properties` |
| `[[profile_family]]` | `name`, `type` |
| `[[profile]]` | `name`, `type`, `family`, `parent`, `values`, `tags`, `effects`, `trigger` (for an act), `aims` (an act aimed at someone, `false`), `kept` (an act whose facts are never only counted, `false`), `rooms` (places born inside) |
| `[[effect]]` | `name`, `family`, `strength`, `days`, `needs` (`all` or `any`), `tags`, `add`, `percent`, `add_min`, `add_max`, `add_speed`, `cut_values`, `cut`, `actions`, `reaches` (`self`, `present` or `residents`) |
| `[[link]]` | `name`, `from`, `to`, `sensitivity`, `coefficient`, `scope` (`self`, `contents`, `contacts`, `container`), `replaces_copy` (only with `contents` and `from` equal to `to`), `here` (only with `contents`: read where the entity is, not where it lives; the groups it is part of still come first), `place` (only with `contacts`), `response` (`steps`, the default, or `gradual`), `days`, `lasting`, `worsens` (`up`, `down`, `both`), `recover_days`, `theme`, `days_property`, `days_with` (`shorter` or `longer`) |
| `actions` of an effect | see [values](values.md); a `change` takes `wears` (`times`, `lasting`, `recover_days`, `days_property`, `days_with`) |
| `[[trigger]]` | `name`, `when` (conditions; `share` on a value of the actor is the least percent of a group it must be true of), `chance` (percent, 100 if absent), `wait_days` |
| `[rules]` | `bar` ([-100, 100]), `speed`, `acceleration`, `front_braking`, `turn`, `modes`, `accepted_risk` (5), `risk`, `trip_acts`, `protection`, `ways`, `days_per_year` (364), `levels`, `resistance`, `reactions`, `max_intensity`, `max_sensitivity`, `turn_keeps` (70), `slowest` (5), `calm_days` (60), `revive` (17), `most_lasting` (300), `days_ratio` ([25, 400]), `risk_ratio` ([25, 400]), `author_days` (90), `fact_years` (10), `tally_days` (30), `effect_packets` (10), `sorting_days` (30), `split_share` (25), `split_segment` (1), `groups_per_place` (20), `merge_gap` (10), `crowd_curve`, `crowd_habit` (see [values](values.md)), `speed_ratio` ([25, 400]), `arrived` (1), `day_factors` |
| `[[entity]]` | `name`, `profile`, `home`, `location`, `profiles` (`name`, `degree`), `effects`, `values` (own resting value by property), `orbit` (`around`, `distance` in kilometres, `days` for a turn, `angle` in degrees, taken within 360); for a group, `headcount`, `parent` (the group it is part of) and `spread` (by bar, how many rest in each segment, `"-1"` below the middle, `"1"` above) |

- `properties` of a type names those that concern it. A profile gives one more, or takes one
  away, with `has` in its `values`. A property an entity does not have is not shown, not computed,
  and a value for it is refused. A place declares what it hands down to those who live there.
- Each profile type has exactly one profile without a parent. It holds the defaults of the type.
- `values` maps a property name to any of `has`, `base`, `min`, `max`, `speed`. What a profile leaves
  out comes from its parent, then from the property. Taking a property away is `{ has = false }`
  and nothing else.
- `tags` is a list of `{ tag, gesture, visibility }`. `gesture` is `gives` (default), `removes`,
  `shows` or `masks`; `visibility` is `visible` (default), `discreet` or `hidden`.
- A bar stays within `bar`, which holds zero; `resistance` lies past both ends.
- `[rules]`: `levels` is where each level of a bar starts, on either side of zero, as many as
  wanted up to 50. `reactions` and `day_factors` then take one figure per segment, `2 × levels + 1`,
  lowest first: `reactions` says how strongly a bar used as sensitivity makes one react, in
  percent. `day_factors` may only be left out with four levels
  ([0018](../decisions/0018-the-shape-of-bars-is-a-setting.md)).
- `add` and `percent` map a property to whole points or percents; `cut_values` lists properties and
  `cut` lists effects. `days` is how long the effect lasts once put on an entity.

## Places

Places are entities of any profile, one inside another through `location`: a system, a planet, a
city, a district, a building, a room. Contacts are those in the same place, the smallest one.

`place` in `[rules]` names the tag of a place. With it, one is put only in what has the tag: who
is sent into something else goes to its first room, and is refused if it has none. What is a place
itself, a room or a planet, can be held by anything.

`docking = { size, largest }` in `[rules]` names two numbers: how large a traveller is, and the
largest a place takes. Who is larger does not set out for it: it aims for a station, or stays where
it is. A place without the number, or at zero, takes any. A room has its own limit, not that of
what holds it.

A ship is not a place: its profile lists its `rooms` (`name`, `profile`), born with it, in order,
and named `<ship> / <room>`, so that `location` can name one. A profile without `rooms` has those
of its parent; a room holds no room. A ship may have none, as a drone. An entity of the files may
not have ` / ` in its name.

A link between contacts may name, in `place`, a number of the place they are at. That number,
compared with its `reference`, multiplies the push: with a reference of 100, a tavern at 150
spreads it half as much again and a library at 50 by half. Each type of place gives its own on its
profile, an effect can change it for a time, and `max_intensity` references is the most counted.
A place without the number, or a link that names none, lets the push through in full.

## Effects of places

An effect says whom it reaches with `reaches`: `self` (the default) is what has it; `present`
those in it, at any depth; `residents` those who live in it or in a place inside it. What has an
effect for others is not changed by it. `tags` and `needs` then say which of those reached it
counts for, so a part of them by tag needs no setting of its own. A group is reached whole.
Its `actions` still happen once, to what it is put on.
Someone on the way is in no place. A home in another system gives no effect while one is away.

## Trips

An entity with `going` (the name of a place) has set out for it when it enters the world. It
needs a speed: `speed` in `[rules]` names the number that gives it, in kilometres an hour.

A traveller is at that speed from the start, unless `[rules]` also names properties for how it
handles: `acceleration` and `front_braking`, in metres a second each second, and `turn`, the
seconds it takes to turn round. With an acceleration it pushes, coasts and brakes; without a
`front_braking` it turns round to brake, which costs time only on a way too short to coast that
long.

`modes` in `[rules]` lists further ways of moving, as cruising with a special engine:
`modes = [{ speed = "cruise", clear_of = "reach" }]`. Each key names a number: `speed` (a traveller
without it cannot move that way), `acceleration`, `front_braking`, `turn`, and `clear_of`, read on
a body that turns or is turned around: how far off it, in kilometres, the mode cannot be used. A trip
takes a mode where that is quicker: it leaves the reach of the bodies around its two ends in the
ordinary way, and while in the mode goes round the other bodies, and those of the ends that do not move.

## Ways and access

A reserved place only checks who comes in; a closed one also keeps who is inside. `seconds`
wins over `metres`. A place (`[[entity]]`) is open unless it says `access = "closed"`, or `access = "reserved"` with
`pass_tag`, the tag that passes. A `[[way]]` joins the two places of `between`, in both directions,
with an optional length (`metres`), a fixed time (`seconds`, a portal) and the same access keys.
As a passage, it may let in `at_once` travellers every `interval` seconds, both directions counted
together: the others set out when their turn comes. `chance` with `effect` is what taking it risks,
drawn on arrival, for the traveller and all aboard.
A ship whose `going` is shut to it stays where it is.

## Zones

A `[[zone]]` lies `around` an entity, up to `outer` kilometres (from `inner` for a ring), and
keeps `pace` percent of a ship's speed; 0 lets no one through, and the ship curves round it or
stays. `eased_by` names a number of the ship that takes that percent off the slowing. It is there
from `starts` (days), for `lasts` days, again `every` so many days.

`danger` is the chance, in percent for a day spent in it, that `effect` is put on the ship and
those aboard, under way or at rest (a ship is what has a speed; places and people without one are left alone); `eased_by` takes off the danger
too. A ship goes round a zone whose danger, times its strikes in a field and what the mode multiplies it by, is past
`accepted_risk` (in `[rules]`, 5 by default; `risk` there names a number of the ship that replaces
it for that ship), unless its entry says `cross = true`.

`rock` makes the zone a field of rocks of that mean size, counted as the docking size of ships is:
a ship is struck once a day, and once more for each time it is as large as the rocks, each strike
drawing a rock of up to twice the mean. A rock larger than the ship puts `crush` instead of
`effect`. Where a mode goes round a zone that the ordinary way takes, the ship leaves the mode to cross
it when that is quicker, also from or to a place in it; it tries all such zones on its straight line
at once, where they are when it leaves. `most_strikes` in `[rules]` (24 by default) is the most strikes of a day. A mode of `[rules]` may say `danger`, what the danger of zones is multiplied by in it.

`protection = { hull, shield, recharge, raise, kept }` in `[rules]` names numbers of a ship: the hull it has when
whole, the most its shield holds, what the shield gets back in a day, the seconds of game time it takes to
come up, and, above zero, that it stays up in the modes that lower shields. A mode says `lowers_shields = true`
when shields are down in it: a shock then goes to the hull, as it does while the shield comes up after. A
captain who would not take the shocks of a zone that way leaves the mode early enough to have the shield up. `damage` on a `[[zone]]`
that does harm is what one shock takes; in a field, by a rock of the mean size, a rock twice as large
taking twice as much. The shield takes a shock first and the hull what is left, which does not come
back. A shock the shield takes whole does nothing else; one that gets past it puts the effect of the
zone as before. A ship whose hull is gone is broken down: it sets out no more, and under way through
space it stops where it is. A captain also crosses a zone whose shocks of a day their shield, as it
is when they leave, is expected to take all the way through, at its ordinary speed and filling
back on the way, whatever `accepted_risk` says. A ship with none of the
numbers, and a zone without `damage`, are as before
([0031](../decisions/0031-shields-take-shocks-before-the-hull.md)).

`ways = { margin, margin_per_size, bulge, skew, side, sweep }` in `[rules]` makes each captain draw their own way,
a supple line rather than one curve. `margin = [least, most]` is the room kept off what lets no
one through, in percent of its radius: one that accepts more risk than the world does draws in
the lower half, one that accepts less in the upper half. `margin_per_size` adds percent for each
point of the docking size. `bulge` is the most a way is bowed, in percent of its length, even
with nothing to go round: round what is in the way it bows outwards, and where the way passes
on both sides it does not bow, so that it never waves. `skew` moves where the bow is strongest towards one end, so that one turns early and another
late. `side` is how much longer, in percent, a way on one side may be and still be taken.
`sweep = [least, most]` is how long the line is bent: more for a longer, gentler turn, and a tenth
of the span more for each point of docking size, sizes running from 0 to 10. Where no such line goes through, the single curve is tried. Without
`ways`, a way is straight unless something bars it.

`trip_acts = { arrived, no_way, shut, harmed, broken }` in `[rules]` names the acts noted of those who
travel: `arrived` on getting there; `no_way` and `shut` on finding no way, or a door shut or too
small; `harmed` when a dangerous zone harms a ship, once for each collision in a field, or when a way
harms who took it; `broken` when one breaks down, its call for help. A case left out notes nothing.

## Orbits

A body with `orbit` turns around another, which may itself turn: a moon follows its planet.
Without `days` it stays where it is. Anything without an orbit is where its `location` is. A
position is worked out from the date, in whole metres, and never stored.

## Speed

A number moves towards its target by at most `speed` points a day. A bar covers `speed` percent
of the way left, never more than `speed` points for a bar that reaches 100 (in proportion to the
furthest bound of `bar` otherwise), so that a weak cause moves it slowly. What slows
it far from zero, and after turning back again and again, applies to the result. A value within
`arrived` points of its target no longer counts as moving for the calm days.

`rise_pace` and `fall_pace` are `{ property, more }`: the property of the bearer that changes the
speed as the bar leaves zero or comes back, `more` being `faster` or `slower`, within
`speed_ratio`. A bar counts through `day_factors`; without the property the speed is as written
([0017](../decisions/0017-speed-follows-the-causes.md)).

## A push that goes on

A bar that is the source of a link weighs its level, a whole number that jumps where a segment
starts. With `response = "gradual"` it rises little by little instead: exactly one level in the
middle of the first segment, two in the middle of the second, and a straight line between, from
nothing at zero. A number is gradual either way.

A link with `days` changes as it goes on: in the long run `lasting` percent of it is felt, under
100 it wears out and over 100 it gets worse (at most `most_lasting`, itself 10000 at the most).
Only the pushes `worsens` names get worse, and it is then required: `up` those that raise the value,
`down` those that lower it, `both`. Getting used to it takes
about three times `days`, forgetting it three times `recover_days` (`days` if absent). A new push
with the same `theme` wakes a little (`revive`) what was worn. `days_property` names a property of
the pushed entity that shortens or stretches `days`, within `days_ratio`; a bar counts through
`day_factors`, one percent per segment from -4 to 4
([0016](../decisions/0016-a-push-that-goes-on.md)).

## Importing

`just import` adds what the database does not hold yet and changes what reads otherwise. The
folder must hold the whole content, as its files are checked on their own first. A row the files
no longer hold is kept and named; `just import content/trial --remove` takes it away. Nothing is
written if the living world still uses what would go. Each set of settings is kept
([0015](../decisions/0015-settings-of-a-living-world.md)). Stop the server first.

After an update that changes the catalogue, run `just import` before `just serve`: the server
refuses a stored catalogue that no longer holds. To start again from the files, delete the
local database (`docker compose down --volumes`, then `just db`).

An entity of the files is added to the world if no entity has its name yet; an existing one is
left as it is.

## Several systems

| Table | Keys |
| --- | --- |
| `[[system]]` | `name`, `x`, `y` (thousandths of a light-year). New systems go last: the order numbers them |
| `[[passage]]` | `between` (two places), `seconds`, `access`, `pass_tag`; `starts`, `lasts`, `every` (days); `at_once` with `interval` (seconds); `smallest`, `largest`; `accepts` (a list: `property` with `at_least`, or `tag`; one is enough); `collapses` (kilometres); `chance` with `effect` |
| `[[means]]` | `name`, `range` and `load` (numbers), `seconds`, `through` (a tag) |
| `[transit]` | `size` and `patience` (numbers), `usual_patience` (hours) |
| `[[end]]` | `place`, `owner`, `first` (a tag) |

An `[[entity]]` says its `system`, or is in that of its `location` or of what it turns around, else
in the first. Home, location and orbit stay within one system. On the way between two systems, what
is aboard lives its days, cut off from both. What a gate is, a portal or a
floating city, is content: its profile and tags.

Importing adds the passages and ends that are not there and leaves the others; the places of the
systems, the means and `[transit]` are set as written. Taking a table out of the files leaves what it
made in the world.
