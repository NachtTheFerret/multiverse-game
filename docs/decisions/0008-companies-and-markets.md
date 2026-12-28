# 0008. Companies, markets and wages

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Milestone 5: prices, companies, hiring, bankruptcy. Until now nothing belonged to anyone:
machines and ships ran by themselves and inhabitants took what they needed for free. Without
owners there can be no price and no failure.

## Decision

- An economy is something a world is born with. A world without one behaves as before.
- Each machine and ship belongs to a company, owned by an inhabitant. Each good belongs to a
  company or an inhabitant.
- A market per good and per place, once a day: the price comes from what sellers ask and what
  buyers can pay.
- Companies pay wages, pay their owner and can go bankrupt. An inhabitant with savings can take
  an idle machine over.
- Machines and ships wear and use parts. Without one they go half as fast rather than stop: a
  stop would let one missing factory kill the world.
- An owner puts savings back into their idle company when its goods are missed.
- The last two rules above (half speed, owner's savings) are additions to the approved diagram,
  made while building. The owner has not confirmed them yet; both are easy to change. With a
  stop instead of half speed, the whole world collapsed within a year once the parts factory
  failed.
- A company goes bankrupt after 28 days idle without the money to work again: no team for a
  machine, no fuel for a ship.
- Chosen while building, not confirmed by the owner: the 28 days, and that the richest
  inhabitant takes over, a ship whether or not a trip would pay.
- Carriers decide from the prices they know, which may be old.
- The amount of money is fixed at birth. A tax feeds a public treasury, which helps those without
  a post while it has money. Nothing else saves anyone.
- Built in six steps: owners and money; markets; wages and help; carriers and upkeep;
  bankruptcies; the proof and a run of ten years.

```mermaid
flowchart TB
  go["The owner runs the proof"] --> market["Each day, in each place, a market per good:<br/>sellers and buyers make their offers,<br/>a price comes out of their meeting"]
  market --> buy["Inhabitants buy water and food.<br/>Companies buy what they need,<br/>parts to keep their machines among it"]
  market --> ships["Carriers go where it pays,<br/>from the prices they know"]
  buy --> firm{"Can the company pay?"}
  ships --> firm
  firm -->|yes| pay["It pays wages and its owner,<br/>adjusts its wage and its teams"]
  firm -->|no| bust["Bankrupt: posts lost, goods sold.<br/>An inhabitant with savings can take over"]
  pay --> money["Money comes back to inhabitants.<br/>A tax helps those without a post,<br/>while the treasury has money"]
  money --> market
  bust --> market
  money --> poor["Without money one goes without:<br/>nothing saves anyone in secret"]
```

## Rejected

- One company per place or per chain: fewer prices, and a single failure would stop everything.
- No help at all: with 360 posts for 500 inhabitants, many would soon stop eating.
- New money to cover losses: it would hide the faults the fixed amount reveals.

## Consequences

- Photos move to version 7.
- Building new machines (issue 25) and moving them to another place (issue 28) are left for
  later.

## Amendment, 2026-12-28

The proof of the markets failed and work stopped for good after six or seven years. The owner
approved the two fixes below on 2026-12-28. The criteria of the proof are unchanged.

- A bug: a carrier rounded the earnings per second of a small, long trip down to nothing, so ore
  was almost never fetched. Courses are now compared without rounding.
- A setting: the water of the test system ran out. Its two deposits are made a hundred times
  larger. No rule changes.

```mermaid
flowchart TB
  subgraph ore["Ships rarely fetch ore"]
    direction LR
    bug["Before: earnings divided by seconds,<br/>a small trip rounds to nothing"] --> fix["After: the same comparison,<br/>without rounding"]
  end
  subgraph water["Nobody works after seven years"]
    direction LR
    empty["Before: the water deposits empty,<br/>no drink and no food"] --> more["After: a hundred times more water<br/>in the test system"]
  end
  ore ~~~ water
```

## Second amendment, 2026-12-28

Wages only rose while posts stayed empty. With more inhabitants than posts they fell to 1, and
people with a post could not eat. The proof of the markets passed in 15 worlds of 30, as little
ore reached the factory. The owner approved two changes to the test world on 2026-12-28, and
noted that wages too low may well be normal in another world.

- A minimum wage, set by each world and absent by default. The test world sets it to 7.
- Two more ships in the test system, in a following change (issue 35). The criteria of the proof
  are unchanged.
- Photos move to version 12.

```mermaid
flowchart TB
  subgraph wages["Workers cannot eat"]
    direction LR
    low["Before: wages only fall<br/>while every post is filled"] --> floor["After: a world may set a minimum wage,<br/>the test world sets 7"]
  end
  subgraph proof["The proof of the markets fails"]
    direction LR
    two["Before: two ships,<br/>little ore arrives"] --> four["After: four ships<br/>in the test system"]
  end
  wages ~~~ proof
```

