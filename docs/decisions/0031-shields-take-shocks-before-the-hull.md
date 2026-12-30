# 0031. Shields take shocks before the hull

Date: 2026-12-30. Status: accepted by the owner (diagram approved the same day).

## Context

The effect of a zone is put on a ship, and the same effect put twice is one effect: a large ship
struck many times in a field was no worse off than after one strike. The owner asked for several
collisions to do several damages, and said most ships will have shields.

## Decision

```mermaid
flowchart LR
    shock[Shock] --> shield[Shield: takes it first, fills back with time]
    shield -->|what is left| hull[Hull: stays worn]
    hull -->|gone| broken[Broken down where it is, not destroyed]
```

- A zone says what a shock takes (`damage`); a ship says its hull, shield and recharge, by numbers
  `[rules] protection` names.
- Only struck ships keep anything: hull lost, shield spent and when. The recharge is worked out at
  the next shock or departure, so nothing runs every day for it.
- A captain compares the shocks expected all the way through a zone with their shield, as it is
  when they leave and as it fills back on the way; what one day brings must be there from the start.

## Choices made with it

- A shock the shield takes whole puts no effect and notes no harm.
- Shields are down in cruise, but for special ones, and take time to come up (both asked by the
  owner). The mode says it lowers them, the ship how long raising takes and whether its own stay up.
  The charge is left as it was and keeps filling back, until the owner says otherwise.
- A captain counts no shield in a mode that lowers it, and leaves it so much earlier as the shield
  takes to come up, before a zone with shocks, also when bound for a place inside one. Ordered to
  cross, a ship still leaves the mode to cross with its shield up.
- A broken ship stays broken until repairs exist; moving it by hand takes it from where it stopped.

## Left for later

What the charge becomes in cruise, asked to the owner, and the raise time of a trip begun anew (#261).
Repair, rescue and towing; energy and modules; weapons using the same shocks; showing hull and
shield on screen.
