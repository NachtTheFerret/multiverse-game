# Economy

Decision: [ADR 0008](../decisions/0008-companies-and-markets.md).

| File (`crates/sim/src`) | Role                                              |
| ----------------------- | ------------------------------------------------- |
| `economy/setup.rs`      | The money a world is born with, and its bounds    |
| `economy.rs`            | Accounts of money, companies and their owners     |

`World::with_economy` builds an inhabited world where each machine and ship belongs to a company
of its own. `World::economy` reads it. All the money is shared out at birth, in the ledger of the
matter, so the totals check covers it.

Goods still belong to nobody: markets come next.

## Adding a rule

- Money only moves, through `Movement::Pay`. Nothing creates it.
- Draw from `Stream::Economy`.
- Whoever leaves gives their money to the treasury, and their company a new owner.
- A machine or ship built later founds a company without money. One that leaves closes its
  company, whose money goes to its owner.
