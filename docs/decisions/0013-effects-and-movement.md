# 0013. Effects, links and thresholds: how values move

Date: 2026-12-29. Status: accepted. Diagram and rules approved by the owner on 2026-12-28.

## Context

Step 1 gave every entity values that never move. The world must now change day after day, and
show why, with every number written in content.

## Decision

- An effect is counted when a value is read, never stored into it, so it counts once however
  long it lasts. Additions come first, then the sum of percentages; a bar takes additions only.
- Of one family of effects, only the strongest stays.
- A link pushes a property towards a target; a value takes one step a day. A bar slows as it
  leaves zero.
- Thresholds note facts; the reaction comes the next day and waits before happening again.
- World settings (levels, pace, reactions, caps) are content, not code.

```mermaid
flowchart TB
  file["The owner writes links, effects and thresholds in a trial file"] --> check{"Import: is the file correct?"}
  check -->|no| refused["Refused with the reason, nothing changes"]
  check -->|yes| world["The trial world is made again"]
  world --> time["Time advances on the server: pause and pace from the screen"]
  time --> day
  subgraph day["Each day, in each system"]
    a["Note the values of the day before"] --> b["Effects start or end"] --> c["Who pushes whom"] --> d["Each value takes one step"] --> e{"A threshold crossed?"}
  end
  e -->|yes| fact["The next day: a fact is noted"]
  day --> save[("Spread save, with effects, facts and waits")]
  day --> screen["Screen: curves, facts and why this value"]
  fact --> screen
```

Returns that weaken need the world to remember more. Diagram approved by the owner on
2026-12-29:

```mermaid
flowchart LR
  subgraph today["Today: the world keeps, for each value"]
    a["its resting value and its value of the moment"]
  end
  subgraph added["Added: it also keeps, for each value that moves"]
    b["its way, the last day it moved, the pace it has left, the targets it headed for lately"]
  end
  today --> added --> c["Repeated turns: it slows down. A new cause or 60 quiet days: full pace."]
```

## Rejected

- Writing effects into the stored value: it would compound each day and need undoing.
- A fixed reaction formula from the sensitivity bar: someone who does not care would be pushed
  fully, and someone who hates it not at all. Each segment has its reaction instead.

## Consequences

- Reading a value walks the effects of the entity. To be timed against the step 0 threshold.
- A day works out once who is where, each value and the effects of each entity. At the load of
  step 0 (5,000 people, 40 properties, 200 links), with 3 effects and 50 triggers each, it takes
  0.3 s on one core, above the 0.2 s aimed at (issue 83). `lab day` times it.
- One lock holds the running world: a day and its save block the readers for that time.
- A place pushed by its town through a link stops copying that value from it, so it is not
  counted twice.
- A value that keeps turning back loses pace (`turn_keeps`), so that returns weaken: the swing
  narrows to a small slow wobble, not to nothing, because links read whole levels.
