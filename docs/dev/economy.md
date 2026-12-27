# Economy

Decision: [ADR 0008](../decisions/0008-companies-and-markets.md).

| File (`crates/sim/src`) | Role                                                    |
| ----------------------- | ------------------------------------------------------- |
| `economy/setup.rs`      | The money and first prices of a world, and their bounds |
| `economy.rs`            | Accounts, companies and their owners                    |
| `economy/market.rs`     | The daily market: who buys, at what price               |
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

There are no wages yet: money ends up with the companies.

## Adding a rule

- Money only moves, through `Movement::Pay`. Nothing creates it.
- Draw from `Stream::Economy`.
- Whoever leaves gives their money to the treasury, and their company a new owner.
- A machine or ship built later founds a company without money. One that leaves closes its
  company, whose money goes to its owner.
