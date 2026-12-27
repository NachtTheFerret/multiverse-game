# Economy

Decision: [ADR 0008](../decisions/0008-companies-and-markets.md).

| File (`crates/sim/src`) | Role                                                    |
| ----------------------- | ------------------------------------------------------- |
| `economy/setup.rs`      | The money and first prices of a world, and their bounds |
| `economy.rs`            | Accounts, companies and their owners                    |
| `economy/market.rs`     | The daily market: who buys, at what price               |
| `economy/work.rs`       | Wages, what owners take, tax, help, teams               |
| `matter/stores.rs`      | Which account each machine, ship and person draws from  |

`World::with_economy` builds an inhabited world where each machine and ship belongs to a company
of its own. `World::economy` reads it. All the money is shared out at birth, in the ledger of the
matter, so the totals check covers it.

## Goods and markets

- A company keeps its goods where its machine or the two ends of its ship are. An inhabitant
  keeps a few days of what they eat and drink, and starts with them.
- An hour into each day, in each place, buyers take from the cheapest sellers while they can pay.
  Who buys first is drawn.
- A seller asks more when everything went or someone was turned away, less when most stayed.
- A factory only buys inputs if a batch is worth it at its own price. A ship only buys cargo it
  can sell no cheaper.
- A machine stops once two days of its output stay unsold.

## Work and money

Each morning, before the market:

- A company with posts looks at its stock and money. It drops a team while its output stays
  unsold or when it cannot pay, takes one back when stock is short, lowers its wage while it
  loses money and raises it while posts stay empty.
- It pays each worker, or shares what it has. Its owner takes a tenth of what it holds above its
  starting money.
- Savings above what the content leaves untaxed are taxed. The treasury gives those without a
  post what they miss to buy their reserve, while it has money. Nothing else saves anyone.
- No seller asks less than what one unit costs it.

A company out of money stays idle: bankruptcies come later.

```sh
just economy          # seed 42, one year, one line a month
```

## Adding a rule

- Money only moves, through `Movement::Pay`. Nothing creates it.
- Draw from `Stream::Economy`.
- Whoever leaves gives their money to the treasury, and their company a new owner.
- A machine or ship built later founds a company without money. One that leaves closes its
  company, whose money goes to its owner.
