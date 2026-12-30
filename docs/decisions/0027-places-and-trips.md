# 0027. Places, access and contact

Date: 2026-12-29. Status: accepted. Diagram approved by the owner on 2026-12-29, the last part
(contact by type of place) the same day.

## Context

Step 3 gives the world its places and the trips between them. It also asks what changes with the
place one is in: who is around, how much is caught from them, and what the place itself does.

## Decision

The record covers the whole step; its parts arrive one by one (issue 158). Nesting and contact
come first.

- A place is an entity; places nest through where each one is. A vehicle holds places (see below).
- Contacts are those at the same place, the smallest one. A link between contacts may name a
  number of that place which multiplies its push, so each type of place says how much people
  influence each other there, link by link.
- Every way and every place is open, closed or reserved to a tag, checked on leaving and on
  arriving.
- A trip is timed to the second; its position is computed when asked and never stored step by
  step.
- Between systems a traveller goes as a message: never in two systems, never in none.
- An effect of a place says whom it reaches: the place, those who are there or those who live
  there.

```mermaid
flowchart TB
  subgraph places["Places are nested entities"]
    system["System"] --> planet["Planet (orbits)"] --> city["City"] --> district["District"] --> room["Building, room"]
    system --> ship["Ship: holds places"]
    system --> station["Station: orbits or stays"]
  end
  access["Access of each way and place: open, closed or reserved"] --> leave{"On leaving: may it pass?"}
  order["Order to leave"] --> leave
  leave -->|no| stays["It stays, a fact says so"]
  leave -->|yes| trip["Trip: who, from, to, way or vehicle, times to the second"]
  trip --> length["Time = distance / speed, to where the target will be"]
  length --> way["On the way: position computed when asked"]
  way --> arrive{"On arriving"}
  way -.->|interrupted| again["A new trip starts from there"]
  way --> other["Another system: the traveller goes as a message"]
  arrive -->|closed meanwhile| waits["It waits at the door or turns back"]
  arrive -->|open| there["The traveller changes place"]
  there --> causes["Its causes change with the place"]
  reach["Effect of a place: the place, those there or those who live there"] --> causes
  contact["Contact: those at the same place, scaled by the place"] --> causes
```

## Orbits

- Positions are in one plane per system, in whole metres, from a written table of sines: a replay
  gives the same metres on any machine.
- An orbit replaces where a thing is as what its position is counted from; without one, a thing
  is where its `location` is. Positions never come back to themselves.

## Trips

- A trip is kept with its traveller: destination, dates of departure and arrival, both ends.
  What is aboard stays inside it and so comes along. While under way the traveller is nowhere,
  so it meets no one outside, and it can be neither moved by hand nor sent again.
- Speed is a number the settings name, in kilometres an hour. The date of arrival is fixed at
  departure, aimed where the destination will be then.
- A region ends its own trips at the daily beat, so that its photo holds all of them. This
  is preferred to an event in the world's queue: the place changes at the beat that follows the
  date, and the position is already that of the destination in between.
- A group travels whole: it neither splits nor merges on the way.

## Ways and access

- A way serves a trip that goes from one of its ends to the other; elsewhere a trip is a
  straight line. Owner and toll come with the step that brings money.
- A way has a capacity and a danger, as a passage does (diagram approved by the owner,
  2026-12-30). Waiting at a full way follows record 0032. The harm is drawn once, on arrival.
- Leaving checks the closed places left and every shut place entered; arriving checks those
  entered. A reserved place keeps no one in. Turned away at the door, a traveller waits, tried
  again at each beat, or turns back the way it came.
- Between two systems, when the gate left by has gone (a vehicle that moved on, a gate ended),
  turning back goes to another gate of that system, and without one to that system through the
  void, slowly (diagram approved by the owner, 2026-12-30). The first that lets it in, by
  identifier, is taken; without a gate, the first such place that nothing holds.
- The tags of the traveller alone are checked, not those of who is aboard: fraud and controls
  are stage 11.

```mermaid
flowchart LR
    shut[Gate aimed at is shut, gate left by has gone] --> other[Another gate of the system it came from]
    other -->|none| void[Through the void, slowly]
```

## Zones

Approved by the owner on 2026-12-29.

```mermaid
flowchart TB
  order["Order to leave"] --> path{"Does the straight line meet<br/>what lets no one through?"}
  path -->|no| straight["Straight"]
  path -->|"a wall, or a risk past the accepted one"| around["A gentle curve round it"]
  order -->|"ordered to cross"| risk["The risk is taken: only walls curve it"]
  risk --> path
  around -->|none goes through| stay["It stays"]
  straight --> time["Duration from the length and the pace in each zone,<br/>read where the zone is when the ship gets there"]
  around --> time
```

- A danger past the accepted risk curves the path as a wall does, unless the order says to cross.
  A ship may accept its own risk, by a number the settings name (the owner, 2026-12-30).
  Each beat draws for the hours of the day gone by that a ship under way spent inside; what has a
  speed and stands still risks the same (the owner, 2026-12-30). The same seed, ship, zone and day draw the same.
- A zone is around an entity and goes where it goes; it may come and go.
- The path is fixed at departure and kept as points: a replay gives the same trip. A trip along
  a way with its own length or time crosses no zone.
- The curve leans no more than needed; the quicker of the two sides is taken. Slowing alone
  curves nothing. Caught in one that lets no one through, a ship may
  only draw away from its middle.
- A moving zone is looked at along each of 256 pieces of the path, 128 times a turn, 1 024 times
  a piece at most: one that turns more than eight times while a piece is flown may be missed.

## Rejected

- A fixed percentage written on each type of place, read by a rule of its own: a second way to set
  a value, which effects and homes would not reach.
- One percentage for every link: a disease and an opinion do not spread alike.

## Consequences

- A place declares the number in its type like any other value, so the inspector shows it.
- A link from the contents says whether it reads where one lives (the default, then where one is)
  or only where one is (`here`), so that a visitor feels the city they are in (the owner,
  2026-12-30).

## Between systems

The owner approved on 2026-12-29 four means of crossing (the void, portals, wormholes,
teleportation), one kind of trip told apart by settings, and that a shut place stops a
teleportation too. This part is what they share; each means arrives in its own change.

- A passage joins a place of a system to a place of another, takes a fixed time and may be shut.
  It belongs to the world: a region never reads another.
- A departure takes the traveller out of its region with all that is aboard and what is written
  of them. The world holds it until a day finds it due, then hands it over.
- A shut door keeps it between the two; it can only be sent back the way it came.
- Facts stay in the region where they happened, but for those of aboard, which land with it.
- What was flying to the traveller, or from it, now flies to the gate it left by, or from it.
- A group whose other part stays behind is a group of its own.
- A home in another system is not read. What it gave on departure is remembered, and read while
  the home is out of reach. It pushes nothing from there.
- Between two systems, what is aboard lives its days as the rest of the world does, whatever the
  ship (the owner, 2026-12-30: even a pilot alone in a fighter has feelings). It reads nothing
  outside itself. What happens aboard is told where it arrives. What is born aboard takes its
  identifier from the count of the system it left.
- What is inside the traveller, or turns around it, comes along. A walk from one part of it to
  another is over when it leaves.
- What caused a value of a traveller stays with the facts of the system it left.
- A departure that would leave the gate counted from itself is refused; a gate is never a group.

```mermaid
flowchart LR
  gate["Region A: at the gate"] --> leave{"Passage and place let it out?"}
  leave -->|no| stays["It stays"]
  leave -->|yes| mail["World: a voyage with all aboard, in no region"]
  mail --> due{"Due, and the door lets it in?"}
  due -->|yes| there["Region B: at the other gate"]
  due -->|no| held["It waits, or turns back"]
  held --> mail
```

### Life aboard

The owner saw this diagram on 2026-12-30 and answered that all ships live on the way.

```mermaid
flowchart TB
  day["A day passes"] --> regions["Each system lives it"]
  regions --> voyages["Each voyage lives it, cargo or fighter: all aboard, nothing outside"]
  voyages --> arrival["On arrival, what happened aboard is kept"]
```

Who travels never ends in another group on the way: the voyage is known by them. What one does
aboard (sleeping, eating) and what may happen to a ship on the way are not decided yet.

## Means of crossing

The engine knows two shapes and no name. A **passage** joins two gates: it may be shut, come and
go by a schedule, and risk an effect once a crossing: a portal or a wormhole is what content sets
there; its risk is the one it had when entered. A **means** needs no passage and leaves from wherever the traveller is: its range and load
are numbers of the traveller, its time is fixed or the distance between the two systems at the
traveller's speed, and a tag may let through closed places. Void crossing and teleportation are
two of them; content adds others without code.

- Systems have a position in the galaxy, in metres; a range is in light-years.
- Without the number a range asks for, a traveller cannot use the means. All inside counts one in a load, rooms included. Without the number of a
  load, it takes no one.
- A closed place stops every means, unless the traveller has the tag that passes it.


## The line at a passage

Approved by the owner on 2026-12-29: a traveller waits only if its turn, or the reopening, is
known and within what it accepts.

```mermaid
flowchart TB
  entry{"Open to it, and its size taken?"} -->|no| stays["It stays"]
  entry -->|yes| wait{"Turn or reopening known and soon enough?"}
  wait -->|no| other{"Another way it accepts?"}
  other -->|yes| takes["It takes it"]
  other -->|no| stays
  wait -->|yes| line["In line: first come, first in, so many at a time"]
  line --> enters["It enters at the date of its turn"]
  line -->|new order| leaves["It leaves the line"]
```

- A passage may let only so many in at a time, and only some sizes. The size and the patience of
  a traveller are numbers that content names; a world gives a usual patience, or none.
- A known reopening is one the schedule of the passage gives; a shut access has none.
- Who joins first is first, and the patience covers the whole wait from then. Who has gone from
  its gate has lost its place. Who is past its patience, wherever it stands in line, leaves it
  for a means of crossing or stays where it is; it joins no line again by itself.
- Lines move once a day and at each order. An order reads only the head of each line, and looks
  again at those who have left a place since the last one, which the region notes. Who is past its
  patience behind the head is taken out at the day's reading (#278). A traveller that cannot be let through
  leaves its line; the world goes on. A turn is never dated before the last change of its passage.
- What cannot be taken is left out before leaving. What a traveller knows is read in one place,
  so that knowledge can narrow it later.

## Ends and ejection

Approved by the owner on 2026-12-29.

```mermaid
flowchart TB
  come["At the entrance"] --> both{"Both ends open to it, size taken?"}
  both -->|no| stays["It stays"]
  both -->|yes| line["In line: those the owner lets go first, then by arrival"]
  line --> inside["Crossing"]
  inside -->|the passage shuts on it| thrown["Thrown out beside the way, on a drawn place"]
  thrown --> void["On through the void to where it was going"]
  inside --> there["It arrives"]
```

- An end is a gate: its access is that of the place, and it has an owner and a tag whose bearers
  go first. Taking control of an end comes with organisations.
- A passage says whether it throws out, and how far. It shuts on who is inside when it is taken
  away, closed, or its hours end. One whose hours are known to end too soon is not entered.
- Throwing out is one operation on a voyage, `eject`, which another cause can use.
- A ship carries another through a passage that would not take the small one alone.
- The rank in line is given on joining. A passage that throws out waits for an opening long
  enough for the whole crossing.
- One that cannot move and is thrown out stays adrift until something can tow it.
- No order reaches a traveller between two systems: it goes on through the void.

## Thrust, coasting and braking

A traveller with an acceleration pushes up to its speed, coasts with its thrust off, and brakes.
It brakes with what it has in front, or turns round and brakes with its main thrust, whichever
gets it there sooner. It turns round as it coasts, so the turn costs time only on a way too short
to coast that long. The accelerations and the time to turn round are numbers of the traveller, named
in `[rules]`, so that equipment, mass or side thrusters can set them later without touching a trip.
Without an acceleration, it is at its speed at once, as before.

```mermaid
flowchart LR
  push["1. Push"] --> coast["2. Coast, thrust off"]
  coast --> which{"Which stops it sooner?"}
  which -->|"front thrust"| brake["3. Brake"]
  which -->|"turn round, main thrust"| flip["Turn as it coasts, then 3. Brake harder"]
```

A trip keeps the lengths of its phases. Its position follows the straight line or the legs of the
way, behind by what pushing and braking cost. Two limits: where a zone moves, it is looked for at
the date full speed would get there, and a way that has its own time (`seconds`) has no phase.
Cruising, as a second mode with its own engine, comes next.

## Modes

A further way of moving is a row of settings: the numbers for its speed and handling, and the
number by which a body keeps it away. No code names cruising, so a third way is content.

```mermaid
flowchart LR
  out["Out of reach of the body it leaves, ordinary way"] --> mode["The mode, round the other bodies and the still ones it left"]
  mode --> into["Into the reach of the body it goes to, ordinary way"]
```

Each stage goes from a standstill to a standstill. The quickest of the ordinary way and these is
taken. Limits: the void and the other means between systems take the quickest mode without
looking at bodies; where the bodies of the two ends are is read at departure and at arrival; a
way with its own length or time is gone the ordinary way.

A passage lists what it accepts (`accepts`), approved by the owner on 2026-12-30: a number at a
least value, as the level of an engine, or a tag. One of them is enough; without a list, all pass.

```mermaid
flowchart LR
  gate["Passage"] --> level["Jump engine, level 3 or more"]
  gate --> tag["or tag: magic flux"]
  gate --> none["or no list: all pass"]
```

Towing and ferries for who is refused come later (#200).

## Systems in content

Content writes systems, passages, means, transit and gate owners. A system is numbered by its
place in the list, so new ones go last. Importing adds what is missing and takes nothing away; the places of the systems, the means and
`[transit]` are written over. Its limits are issue #202.

## Ships hold places

Approved by the owner on 2026-12-30.

```mermaid
flowchart LR
  ship["Ship (not a place)"] --> cockpit["Cockpit (place)"]
  ship --> hold["Hold (place)"]
  cockpit --> captain["Captain"]
  hold --> crates["Crates"]
```

- A profile writes the rooms born with what takes it; "place" is a tag that content names.
- One is put only in a place. Who boards without saying where is in the first room.
- Contact, effects and life aboard go room by room.
- A profile without rooms has those of its parent; a room holds no room.
- What is itself a place may be held by anything.
- Rooms count in the load of a means, as all that is inside does.
- A large ship does not set out for a place that takes less than its size; zero takes any.
  Read on trips inside a system only (#208). A room has its own limit, not that of what holds
  it, and one turning back is not measured again. A ship serving as a gate is issue #206.

## Effects of places

Each effect says whom it reaches: what has it (the default), those in it, or those who live in it.
Its tags, which it already had, pick a part of them: no second tag setting was added. It is
worked out when a value is read, with nothing kept for each inhabitant, and skipped altogether in
a world where no effect reaches anyone else. A group is reached whole. Whoever
lives in a ship or in a group is not a resident of where it stands: a crew living aboard a docked
ship is present at the station, not one of its residents (our choice, not yet confirmed by the
owner). What only a part of a group has does not reach others. An effect held by a place
for others is listed on the place as acting on others.
