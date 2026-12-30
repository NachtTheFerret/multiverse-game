# Entities and values

A region (one star system) holds its entities and only what differs from their profiles
(`crates/sim/src/region.rs`). Nothing in a region points outside it.

## Which properties

The list of the type of the birth profile, then what that profile and its parents give or take
away, then what the added profiles do, in the order they were gained: the last one wins. The
others are not resolved.

## The resting value

The first source that answers wins:

1. the entity's own resting value;
2. its birth profile, then the parents of that profile, without the root of the type;
3. for a property given after birth, the added profile that gives it, then its parents;
4. the group or place it lives in (its own value, then its profiles without their root), then
   what that one lives in, and so on; a level that lacks the property answers nothing. A home left
   in another system is not read: what it gave on departure is remembered and answers for it;
5. the root profile of its type, else zero.

The current value is the resting one unless the entity has its own, and is read within the
limits of its birth profile (or of the added profile that gives the property) and of its effects.

`Region::resolve` returns the value and the sources it asked. They are built on demand and
never stored.

## Tags

Birth profile (root first), then added profiles, then the entity's own changes. A profile of any
type can be added; it ends the added profile of the same family. Adding one again
never lowers its degree and keeps who gave it first: only ending it (a cure, or another
profile of its family) takes it down. It changes tags and properties,
and values through its effects. `shows` and `masks` only matter once characters know things.

## Effects

An effect changes what is read, never what is stored, so it is counted once however long it
lasts. It comes from the birth profile, from an added profile (at its degree, 30 % of each
amount at 30) or is put on the entity; the same effect from two sources counts once (both stay named), at the
highest degree.

An effect with `reaches = "present"` or `"residents"` does nothing to what has it: it comes to
those inside it, or living there, from each place around them. Living in a group, or in what can
travel, is not living where it happens to be. What only a part of a group has does not reach
others. Its `actions` still happen once, to what it is put on.

In order:

1. an effect whose tags the entity lacks (all of them, or any) does not count;
2. `cut` cancels a whole effect, `cut_values` every other modifier of a property;
3. of one `family`, only the strongest stays, then the latest.

An effect that is cancelled or weaker cancels nothing; two that cancel each other both fall, and what hangs below such a circle speaks with it.

`add_min`, `add_max` and `add_speed` move the limits and the daily pace of the entity for as long
as the effect counts.

What is stored may go as far as the limits of the profiles, or further where an effect widens
them. An effect that narrows them changes what is read, never what is stored.

A number reads `(moment + additions) × (100 % + percentages)`, never with a negative factor. A
bar takes additions only: a percentage on one is refused with the file. Limits apply last.

## Links and movement

A link pushes a property of an entity: `coefficient × intensity × sensitivity × place`. The intensity is
the level of a bar (from minus to plus the number of levels), or a number over its reference (at most 4). The sensitivity is
for a bar, what `reactions` says of its segment (zero ignores the source, a negative one turns
the push around); for a number, the number over its reference; 1 without one. The caps and the
reactions are settings of the world (`[rules]`). The place counts for a link between contacts that
names one of its numbers (`place`): that number over its reference, from 0 to `max_intensity`, and
1 otherwise (see [content](content.md#places)).
Several sources of one link are averaged; several links add up, also against each other. Each push
keeps every source and what it weighs, the heaviest first.

| Scope | Sources |
| --- | --- |
| `self` | the entity |
| `contents` | the nearest thing it lives in, else is in, that has the property |
| `contacts` | the others at the same place |
| `container` | what lives in it or is in it, directly |

Once a day, every push is read on the values of the day before, then each value takes one step
towards `rest + pushes`. A number moves by at most its speed. A bar covers `speed` percent of the
way left, never more than `speed` points for a bar that reaches 100 (in proportion to the furthest
bound of `bar` otherwise) and never rounded to nothing, so that a weak cause moves
it slowly. Its speed may follow a property of its bearer, rising and falling apart (`rise_pace`,
`fall_pace`, within `speed_ratio`). A bar leaving zero keeps `(resistance - size) ÷
resistance` of its speed, a slow bar does so both ways. A link with `replaces_copy` also stops
the pushed entity from copying that value from where it lives, so that it is not counted twice:
a district pushed by its town takes the town through the link only.

Two things that push each other to and fro would swing for ever. A value that turns back again
and again keeps `turn_keeps` % of its pace at each turn (never less than `slowest` %), so the
swing narrows to a small slow wobble. One turn is free. A target out of what it has been heading
for gives it all its pace at once, and so do `calm_days` days without moving, a value within
`arrived` points of its target counting as still.

## Thresholds and facts

An act is a profile with a trigger. At the end of a day, every entity for which all the conditions
hold, whose wait is over and whom chance picks is noted. The next day the act happens: a fact keeps
what, who, where, when and the earlier fact that moved a value the conditions look at
(the latest one; it is kept even if the value has since come back). The same act
cannot happen again to the same actor before the wait is over. Chance is drawn from the seed of the
world, the act, the actor and the day, so a replay draws the same.

A condition is on the `actor` or its `place`: a value `at_least` or `at_most` a number of points,
or a tag it `has` or `lacks`. A tag condition alone holds for places as well as people.

A condition can be a risk instead of a bound: `property`, `risk_from`, `risk_to` and `percent`. There
is no chance up to `risk_from`; it rises to `percent` a day at `risk_to` and stays there. `curve` says
how: 1 in a straight line, 2 (the default) or 3 slowly at first. A `risk_to` below `risk_from` is a
risk that grows as the value falls. `less_with` or `more_with` names a number of the actor, against
its reference, that divides or multiplies the chance, within `risk_ratio`. Several risks, and the
`chance` of the trigger, multiply. The act waits `wait_days` whatever brought it.

The fact of an act whose profile says `aims` keeps who it was aimed at: on the day the trigger draws, the source of the
strongest push towards the bound, after wear. The actor is never a source. Among neighbours taken
on average, the one who pushes the most. A place that pushes is the target, unless somebody is
behind it, the way it pushes: whoever put by an act an effect that still counts on the place and
adds points or
a percentage to the value it pushes with (moving its limits does not count), for as long as it lasts, or moved that value for good, by a level
or more and less than `author_days` ago. The later of the two is aimed at. A level is the first of `levels` for a bar, the reference for a
number. What counts is what the value really moved, after habit and bounds. Each place remembers,
for each value, the last move that large and who made it: smaller moves leave it standing, another
large one replaces it. Nothing from outside, nobody.

The effects of an act, and of the acts above it, are put on the actor, and their `actions` are done once, in order: all the
actions of one effect, or none. An action is on the `actor`, the `place` or everyone `present`
(`with_tag` narrows them; among those present, one a deed does not concern is left out), and does one thing: `change` a value `by` some points, `add_tag`,
`remove_tag`, `put_effect`, `remove_effect`, `add_profile` (with a `degree`) or `remove_profile`.
A `change` can be got used to: `wears = { times, lasting, recover_days }`, with `days_property` and
`days_with` to make `recover_days` follow a number or a bar of the target. Each entity counts, for
each act and property, the times it remembers. It feels all of the change the first time, and only
`lasting` percent of it at `times` remembered,
which only acts close together reach: some is forgotten between two. Without the act the count is halved after `recover_days`,
a third after twice that. Without `wears` a change is felt in full every time.

A changed number stays changed; a changed bar comes back unless the change is `lasting`. An effect
put by an action does not run its own actions.

## What is kept of the past

Each act that happens is a fact: who, where, when. Facts are kept one by one for `fact_years`
years. On the first day of each year, the older ones are added up, one total for each place, act and
year, and dropped. A fact stays whole when its act says `kept`, or while it is still the last cause
of a value or of an act on its way. What was added up does not come back when `fact_years` grows,
and the screens only list the facts still kept.

## Groups

A group is one entity that stands for `headcount` members, born from their profile: it takes its
properties and resting values as a person would. Characters written by name are not counted in it.
On each bar its members are not all alike on, it holds at most one part per segment of temperament
(nine with four levels): how many, and where their bar is now. A part rests the middle of its
segment away from where the group rests. Counts are never rounded. A group may be part of another;
its `headcount` counts only those in none of its subgroups.

Every part takes its own step each day, towards its rest and the same pushes as the others. What
reads the value of a group reads the average of its members; what reads how strongly a group pushes,
or how strongly it reacts, averages the level or the reaction of each part, so that those at the far
ends still count. A group weighs as many members among neighbours, and its members are neighbours of
each other. The groups it is part of hold it, as a home does, for links that push by what holds one.
It gets used to a push with one habit, and turns back and forth as one.

A group acts through some of its members: those of each part the conditions are true of each have
the chance a person would, and a condition with `share` asks for that much of the group at least. A
few do it each day: as many as would in the long run of people alone, who do it and then wait
`wait_days`. With a chance `p` a day, a member does it once in `wait_days - 1 + 1/p` days; a group
does not wait itself. The part of a member left over is one on the days chance has it. What a group
does is told by one fact for each stretch of `tally_days` days, place and target, which counts the
members who did it. That fact keeps the date and the cause of the first time in the stretch. What a
group does to others weighs as many as did it (see "What acts do to others"). The first value
the conditions read counts the members part by part; the others thin them out.

A change the group makes to itself reaches each part by the share of it that did it; a `lasting`
one moves the rest of the group by the share of the whole. An effect the act brings, or puts on the
group, is put on those who did it. A tag, a profile or the removal of an effect it does to itself is
done only when all its members took part (#142). What another's act does to those present reaches
every member.

### An effect held by a part

The group notes how many members have the effect, in at most `effect_packets` packets: those given
it within the same stretch (the duration shared out among the packets, in whole days) end together,
a duration after the stretch begins. So some end up to a stretch early, even those given it again. An effect that never ends needs one packet. When an act put it, each packet
also notes how many members of each temperament it holds, on the bar that told who acted: those who
did it calm down, not members drawn at random. Put on a part by other means, the members are drawn
from the whole group. Those given it again start it over, so no more members have it than there are;
how many of them had it already is rounded by a draw, the same at each replay, so that members
given it a few at a time gather as they would by chance.

It is counted only when read. Each segment reads the average of its members, with and without the
effect, and the thresholds and the distribution count each of them. Who holds one effect says nothing
about who holds another.

Three limits of this. The lowest value, highest value and pace that effects move are averaged over
the whole group, and an effect held by a part never cuts them. Past eight effects held in part, the
smallest count for their share of everyone, and one of them that cancels another cancels it for all.
Counting the group again (a new headcount) drops the effects held in part.

### What acts do to others

A change an act makes on the place or on those present depends on how many did it that day,
people and groups together, counted on each target: splitting or merging groups changes nothing.
On a number (a stock, a purse) it is made once for each: a quantity adds up. On a bar, a crowd
weighs less than its people. The effect is that of one person times what the crowd weighs:

| People | 1 | 2 | 10 | 100 | 1,000 | 10,000 |
|---|---|---|---|---|---|---|
| Weigh, by default | 1 | 1.4 | 3 | 10 | 32 | 100 |
| On one used to 1,000 | 1 | 1 | 1 | 1.8 | 16.5 | 91 |

`crowd_curve` gives the points (pairs of people and weight, from `[1, 1]`; a weight is never more
than its people). Between two points the weight follows the square root of the people, and past
the last one it keeps growing as it did before it. `crowd_habit` names the number property of the
target that says how large a crowd it is used to; with none named, or nothing carried, it is used
to none. It weighs `1 + (w - 1) * n / (n + used)`, where `w` is what the curve gives `n` people.
Getting used to an act counts what the crowd weighs, not its people. What an act does to the actor
itself, and what it does that is not a change (an effect, a tag), is done as before.

### A group that splits

Every `sorting_days` days (30, zero never), at the end of the beat, a group splits in two when
its members stand in two camps on a bar that splits groups (`splits_groups`, no by default): at least `split_share` percent of it (25) past the
segment `split_segment` (1) from the middle, below, and as many above. The first such bar, in the
order of the content, splits it; nothing else is looked at until the next check. No group splits
at a place where `groups_per_place` (20) already live.

The members who are below the middle segment that day leave, whatever their temperament, and
those in the middle stay. Those who leave are the new group, named after the first with a number.
Every other bar gives it as many of each temperament as its share of the group. An effect held by a
part goes with those who have it: exactly when it notes their temperament on the bar that splits,
in proportion otherwise. Both keep the home, the place, the profiles, the tags, the parent group and
what the members got used to. The facts, who lives in the group and the groups inside it stay with
the first. No member is made or lost. Groups that live nowhere count as sharing one place.

### Groups that make one

At the same check, after the splits, two groups make one when they were born from the same
profile, live at the same home, are at the same place and inside the same group, have the same
added profiles, tags, resting values of their own and numbers, and on no bar does the share of
members in a segment differ by more than `merge_gap` points (10), effects left aside. The larger
one stays, the older of two as large, and keeps its name. Members of one temperament are counted
together, at the average of where they were; what they got used to is averaged the same way. An
effect of one of them stays with those who had it. Who lived in the other group, and the groups
inside it, move to the one that stays. The other ends: it is no longer shown or computed, and
stays in the region so that its facts name it.
