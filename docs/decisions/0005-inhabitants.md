# 0005. Inhabitants, their needs and their posts

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Milestone 4: inhabitants with needs, a job, a home and decisions. A small shop must not end up
with fifty employees, every movement must be visible, and a world must be able to fail: a bad
place or bad leadership should break the balance.

## Decision

- Each inhabitant is followed one by one. Beds and posts are counted: a home takes no more
  people than its beds, a machine hires its crew once for each of three shifts. A team is hired
  whole or not at all, and every workplace gets its first shift before any gets a second one.
- Needs are water, food and sleep. Only the date each was last satisfied is kept.
- An inhabitant decides when an activity ends, never in between: go to work, work, go home,
  sleep, or idle for one to three hours.
- Water and food are taken from the stock of the place, one unit of each about once a day. Who
  finds none waits, and is served when goods arrive, after the machines and ships that were
  waiting for them.
- Walking between two buildings is a dated trip, the same as a ship's.
- A machine with posts starts only while its whole crew is there. What has started ends.
- There is no money yet: prices and wages come with the markets.
- Nothing saves a population. Without enough production, it goes without.
- "Stuck", set before any run: more than two days without drinking, eating or sleeping, or
  nothing planned.

```mermaid
flowchart TB
  go["The owner runs the proof"] --> birth["500 inhabitants are born on two planets.<br/>Each takes a free bed and a free post,<br/>near each other if possible"]
  birth --> think["An activity ends: the inhabitant picks the next<br/>from thirst, hunger, tiredness and shift"]
  think --> move["Changing building is a dated trip,<br/>with a position at any time"]
  move --> act{"What now?"}
  act -->|drink or eat| eat{"Water or food in the place?"}
  act -->|sleep| sleep["Sleeps at home"]
  act -->|work| work["Holds their post. A machine starts<br/>only while its team is there"]
  eat -->|yes| consume["The stock goes down, the need is met"]
  eat -->|no| wait["Does something else,<br/>served when goods arrive"]
  consume --> think
  wait --> think
  sleep --> think
  work --> think
  think -->|after a year| check{"Anyone over two days without drink,<br/>food or sleep, or with nothing planned?"}
  check -->|no| win["Proven"]
  check -->|yes| fail["Failed: says who, when and what was missing"]
```

## Rejected

- Prices and wages fixed by hand now: they would be thrown away when the markets set them.
- Machines that run without their team: a job would change nothing.
- Updating needs hour by hour: it costs time for what can be computed when read.
- Crowds and groups: they come when the population outgrows one by one.

## Consequences

- A world without inhabitants, or a machine without posts, behaves as before.
- Births, deaths, moods, traits and changing jobs do not exist yet.
- Lower-ranked inhabitants are served first when goods are scarce.
