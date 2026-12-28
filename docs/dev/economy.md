# Economy

Decision: [ADR 0008](../decisions/0008-companies-and-markets.md).

| File (`crates/sim/src`) | Role                                                    |
| ----------------------- | ------------------------------------------------------- |
| `economy/setup.rs`      | The money and first prices of a world, and their bounds |
| `economy.rs`            | Accounts, companies and their owners                    |
| `economy/market.rs`     | The daily market: who buys, at what price               |
| `economy/work.rs`       | Wages, what owners take, tax, help, teams               |
| `economy/bankruptcy.rs` | Companies that fail, and who takes their machine        |
| `economy/haulage.rs`    | Where each ship goes, and what its captain knows        |
| `matter/upkeep.rs`      | Wear, parts, and what stands still                      |
| `matter/stores.rs`      | Which account each machine, ship and person draws from  |

`World::with_economy` builds an inhabited world where each machine and ship belongs to a company
of its own. `World::economy` reads it. All the money is shared out at birth, in the ledger of the
matter, so the totals check covers it.

## Goods and markets

- A company keeps its goods where its machine is, or at each place of its system for a ship. An inhabitant
  keeps a few days of what they eat and drink, and starts with them.
- An hour into each day, in each place, buyers take from the cheapest sellers while they can pay.
  Who buys first is drawn.
- A seller asks more when everything went or someone was turned away, less when most stayed.
- A factory only buys inputs if a batch is worth it at its own price. A ship only buys cargo it
  can sell no cheaper.
- A machine stops once two days of its output stay unsold.
- Each good has a going price in each place, sold there or not: it rises while buyers are turned
  away.

## Carriers and upkeep

- Each day, an idle ship picks the good, source and destination that earn the most for the time
  of the way, fuel counted, and leaves to others what they already go to fetch. If nothing earns,
  it stays.
- News travels 1,000 units of distance a day: a far price is an old price.
- A ship keeps its fuel, cargo and parts in its hold.
- After a number of days of work or trips (`[upkeep]` in `content/economy.toml`), a machine or
  ship uses up a part. Without one it goes half as fast. It pays at most a quarter of what it can
  for it.

## Work and money

Each morning, before the market:

- The owner of a company with no team, whose goods are missed, puts savings back into it: a
  few days of wages and a day of inputs.
- Short of money, such a company starts again with one team at the wage it can pay.
- A company with posts looks at its stock and money. It drops a team while its output stays
  unsold, when it cannot pay or when it has nothing to work on, takes one back when stock is short, lowers its wage while it
  loses money and raises it while posts stay empty.
- `minimum_wage` in `content/economy.toml` is the lowest wage a company offers, at birth, when
  it loses money, starts again or is taken over. A world may leave it out: wages can then fall
  to 1. A company short of money still shares what it has.
- It pays each worker, or shares what it has. Its owner takes a tenth of what it holds above its
  starting money.
- Savings above what the content leaves untaxed are taxed. The treasury gives those without a
  post what they miss to buy their reserve, while it has money. Nothing else saves anyone.
- No seller asks less than what one unit costs it.

## Bankruptcies and takeovers

- A company idle for 28 days without the money to work again closes: no team for a machine, no
  fuel for a ship. What it has left is sold at any price, for its owner.
- The richest inhabitant who can pay a team for two days and a day of inputs takes an idle
  machine over, if its inputs are on sale and its output would sell for more than it costs. The
  richest who can pay its fuel takes an idle ship. No spare part comes with it.

## The proof and the run of ten years

```sh
just economy          # seed 42, one year, one line a month
just market           # two worlds, the ore mine cut in half in one
just decade           # seed 42, ten years
```

`lab market` runs a world for 182 days, cuts the ore mine of one of two identical copies and
compares the next 90 days. It passes if metal gets at least 20% dearer and parts then get 10%
dearer or 10% fewer are made. These thresholds were set before the first run.

`just market` fails today with its default seed. The `PASSED` of `just decade` only says that
every total was exact.

Results on 2026-12-28, with a minimum wage of 7 and four ships. One seed proves little: judge
the proof on many.

| Seed | Metal price, whole / cut | Parts made, whole / cut | Proof  |
| ---- | ------------------------ | ----------------------- | ------ |
| 42   | 1001 / 998               | 24 / 22                 | fails  |
| 1    | 354 / 684                | 35 / 26                 | passes |
| 7    | 188 / 369                | 36 / 17                 | passes |

- Over seeds 1 to 30 the proof passes in 23 worlds (15 with two ships and no minimum wage). Ore
  still arrives in small quantities (issue #35).
- Over ten years, seeds 1 to 30, no world is left without work at the end. About 80 of 500
  inhabitants go without something on average (issue #40). In 7 worlds one monthly sample shows
  nobody in post; work is back by the next one.

## Adding a rule

- Money only moves, through `Movement::Pay`. Nothing creates it.
- Draw from `Stream::Economy`.
- Whoever leaves gives their money to the treasury, and their company a new owner.
- A machine or ship built later founds a company without money. One that leaves closes its
  company, whose money goes to its owner.
