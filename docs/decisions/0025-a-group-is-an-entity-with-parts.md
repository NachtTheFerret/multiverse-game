# 0025. A group is an entity with parts

- Status: accepted (approved by the owner on 2026-12-29)

## Context

Crowds must live in the world at a cost that does not follow their size, keep how their members
differ, and be able to split and merge later.

## Decision

```mermaid
flowchart TB
  G["A group: 2000 members, profile Human, living in the district"]
  Sub["A group may hold another, each member counted once"] -.- G
  G --> P["Each bar: at most 9 parts, one per segment of temperament (count, value now)"]
  C["The same causes as for one person"] --> J
  P --> J["Each day each part takes a step towards its rest plus the pushes"]
  L["What is read: how many members in each segment"]
  J --> L
  L --> S["Thresholds and acts on a part"]
  L --> D{"Once a game month"}
  D -- "opposed camps on a bar that splits groups" --> X["Split"]
  D -- "almost alike" --> F["Merge"]
```

A group is an entity born from the profile of its members, with a row that holds its headcount and
its parent group. It so takes properties, resting values, homes, tags and effects as a person does.
A part rests the middle of its segment away from the rest of the group; without a rest of its own
every part would drift to one target. A bar all members are alike on has no part. Nothing about
groups is written in the photo of a world without one.

## How a group acts

```mermaid
flowchart LR
  P["Each part: the conditions true of it, its chance as for one person"] --> R["Each day: members x how often one does it,<br/>counting the wait after"]
  R --> A["A few do it, each day"]
  A --> C["Each part feels the change by the share of it that did it"]
  A --> E["An effect goes on those who did it, noted in packets"]
  A --> F["One fact per stretch of tally_days, with the number of members"]
```

As the owner approved with the retouches of step 2: "in a group, a few people snap each day,
instead of 150 at once". The wait of each member is not held: a group does it at the long-run rate
of people alone, once in `wait - 1 + 1/p` days each. So when a threshold is first crossed, a group
starts at that rate, where people alone would mostly do it in the first days and then wait.

A change made to others (the place, those present) depends on how many members and people did
it that day, counted on each target over groups and people together. The owner approved on
2026-12-29 that it depends on how many act: done once whatever the number, 100 officiants calmed
a room like one, and twice as much once split.

A first ceiling (`most_acting`, 10) made 10,000 people weigh as 10. The owner refused it and
approved on 2026-12-30 a curve that always rises, ever more slowly, and depends on the target: a
crowd that moves an ordinary person does nothing to one used to crowds. It applies to bars;
numbers (stock, money) add up one by one without limit.

```mermaid
flowchart LR
  A["People and group members doing the same act today"] --> C["Count them on each target"]
  C --> Q{"A bar?"}
  Q -- "no, a number" --> N["One person's change, times the people"]
  Q -- yes --> W["The world's curve: 10 weigh 3, 100 weigh 10"]
  H["The target's habit of crowds"] --> W
  W --> E["One person's change, times that weight"]
```

## An effect on a part

```mermaid
flowchart LR
  A["18 members act today"] --> P["Join the packet of this stretch of days,<br/>by temperament"]
  P --> M["At most effect_packets packets (10): those of one end together"]
  M --> R["Read: each segment averages those with and without it"]
```

The owner approved the packets on 2026-12-29, over ending day by day, which would keep one row for
each day of each effect on each group.
Noting the temperament of those who did the act was decided while coding: drawn from the whole group,
an effect meant to calm rioters would land mostly on members who were already calm.

What a group does to others is weighed by how many did it, below. How the lab counts the acts of a
group is left to #141.

## A group that splits

Checked every `sorting_days` days, a month by default, on where the members are on a bar, effects
left aside: a passing effect does not divide a group for good. The camps are counted past the
segment next to the middle one, as the approved mockup shows. Those below the middle that day leave;
those in the middle stay. The thresholds are world rules.

Only a bar that says it splits groups does (`splits_groups`, no by default), so that a passing
difference stays a share of the group. The owner asked for this after the splits were built.

## Groups that make one

Same kin (birth profile, home, place, parent group), same profiles, tags and own values, and no
segment of a bar apart by more than `merge_gap` points. The group that ends is kept as an ended
entity rather than removed, because facts name it.

## Consequences

- A group holds the groups inside it for links of scope `contents`, the nearest holder with the
  property being read, as with homes. Whether this is all that "what pushes the parent" means is
  to be confirmed (#139).

- Photo version 24, then 27 with the packets, 28 with the splits, 29 with the merges and 30 with the bars that split: a base saved before is recreated.
- Who has two traits at once is not known, except after a split.
- Reactions of a group will be an average of its parts: half who love and half who hate give none.
