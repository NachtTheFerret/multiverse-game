# Accounts

Decision: [ADR 0003](../decisions/0003-accounts.md). Code: `crates/sim/src/ledger.rs`.

`Ledger::new` shares out all the money. `apply` takes the movements of one operation and applies
them in order, or refuses them all. A movement can use what an earlier one of the same operation
brought. `check_totals` adds up every account.

## Proof

```sh
just accounts          # seed 42, a million operations
just lab accounts 7    # another seed
```

The lab draws random operations, many of them impossible, and checks after each one that the
totals are exact and that a refused operation changed nothing.

## Adding a rule that creates or destroys goods

Add its `Source` or `Sink`, and move goods only through `apply`.

The ledger of a world is in its matter, so photos and the replay cover it.
