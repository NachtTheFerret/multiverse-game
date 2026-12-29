# 0021. Who a crisis is aimed at

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29.

## Context

A value decides whether someone breaks, not against whom. The owner wants a mood and a target.

## Decision

```mermaid
flowchart LR
  A["The act happens"] --> X["Who it is aimed at: the source of the<br/>strongest push from outside,<br/>written on the fact<br/>(a neighbour, a place, a group, or nobody)"]
```

- Looked at on the day the trigger draws, for every value its conditions watch: pushes towards the
  bound only, after wear.
- The fact keeps the target and the link that named it. The photo goes to version 20.
- A place pushing through what it contains names whoever last moved it, only if that act moves it for good the
  way it pushes: calming a place, or stirring it for a while, names nobody else.
- An act of another that changes the actor's own value is not a push of a link: not a target yet.
- The same strength: the first link, then the first source.

Revised the same day, after an audit, with the owner's approval:

```mermaid
flowchart TB
  A["The act happens"] --> Q{"Does this act aim at someone?<br/>(set on the act, no by default)"}
  Q -- "no" --> N["No target: a vigil, work"]
  Q -- "yes" --> S["Source of the strongest push"]
  S --> P{"A place?"}
  P -- "no" --> W["That one"]
  P -- "yes" --> M{"Did someone move it by a level or more,<br/>less than the set days ago?"}
  M -- "yes" --> W2["That person"]
  M -- "no" --> W3["The place"]
```

- `aims` on an act; `author_days` in the rules of the world, 90 by default.
- A level is the first of `levels` for a bar, the reference for a number, read from what the act
  says it changes, before any habit, and only the last fact that moved the value counts (#122).

Since [0026](0026-who-put-an-effect-on-a-place.md), whoever put an effect on a place is also named
while it lasts.

## Rejected

- Keeping every push: far more to store for nothing that reads it yet.

## Consequences

- Grudges that last and scapegoats will read it (step 8, #115). Groups come with groups.
- A world saved before must be imported again.
