# 0006. Needs and rhythms come from sources

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Water, food and sleep were written in the code, with the same rhythm for everyone, and the day
was a fixed sequence. The owner wants needs and rhythms to come from several sources: a state, a
place, an illness, magic, and others to come.

## Decision

It replaces the point of [ADR 0005](0005-inhabitants.md) that fixes needs to water, food and
sleep.

- A need is data: how it is satisfied (take a good, or rest) and how often it is wanted.
- A source is data: needs it gives, needs it removes, rhythms it changes in percent. The world
  does not know what a source stands for.
- Sources act together. Removing wins over giving, changes of one rhythm add up and stay
  between a quarter and four times the base, so their order never matters.
- An inhabitant carries their own sources and those of the place they live in. Both can start
  and stop at any date. The profile is computed again only then, and counts from the next
  decision. An activity already begun ends first.
- The time a need was absent does not count as going without it.
- What is wanted is compared by urgency: the time waited against the rhythm. What is taken at
  once is all taken. Among rests the most urgent wins, and a rest twice overdue wins over work.

```mermaid
flowchart TB
  b["Before: three needs and their rhythms written in the code,<br/>the same for all, and always the same sequence"]
  subgraph after["After"]
    s1["Source, such as the body"] --> mix
    s2["Source, such as the job"] --> mix
    s3["Source, such as a passing state"] --> mix
    s4["A new source, added later"] -.-> mix
    mix["Sources act together. Each may give a need,<br/>remove one, or change a rhythm by some percent"]
    mix --> profile["Profile of the inhabitant: needs and rhythms<br/>(computed again only when a source changes)"]
    profile --> wishes["Each wish gets an urgency:<br/>drink, eat, sleep, work, do nothing"]
    wishes --> pick["The most urgent wins"]
    pick --> trip["Dated trip, then activity"]
  end
  b ~~~ after
```

## Rejected

- Needs and rhythms by race only: there are several sources.
- Sources applied one after the other, in an order: the result would depend on it, and every new
  source would need a place in that order.

## Consequences

- A new source, or a new need satisfied in a known way, is a change of files only. A new way of
  satisfying a need, or a new wish, needs code.
- The test content behaves as before.
- Photos move to version 5.
- Nothing in the world starts or stops a source by itself yet.
