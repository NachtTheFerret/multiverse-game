# 0028. Trips leave facts

Date: 2026-12-30. Status: accepted. Diagram approved by the owner on 2026-12-30.

## Context

A trip left no trace: nothing said who had arrived, who had been turned away, or which ship a
zone had harmed (issue 172).

## Decision

`[rules] trip_acts` names one act for each of four cases: `arrived`, `no_way`, `shut` and
`harmed`. A place too large a traveller is refused by counts as shut. A case without an act is not noted. The fact is an ordinary one: it is done at the
next beat, with the effects of its act, and is kept and forgotten as any other.

```mermaid
flowchart LR
  case["turned away, arrived or harmed"] --> rule["trip_acts names an act"]
  rule --> fact["a fact: who, where, when"]
```

## Consequences

A harmed ship is noted each day it is harmed. Departures and arrivals between systems are not
noted yet (issue 235). A refusal noted during a day is dated at the next beat.
