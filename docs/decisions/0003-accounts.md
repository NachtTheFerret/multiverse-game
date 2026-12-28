# 0003. Accounts, money and goods

Date: 2026-12-27. Status: replaced by [0009](0009-new-base-of-the-rules.md). Diagram approved by the owner on 2026-12-27.

## Context

Money and goods must never appear or vanish unnoticed: one wrong total reveals a bug before it
spoils a world that cannot be reset.

## Decision

- An account holds sums per currency and units per good, as whole numbers. Its number is never
  reused.
- An operation is a list of movements, applied all together or not at all.
- A movement is a payment, a delivery, a creation through a named source or a destruction through
  a named sink.
- A balance is never negative.
- All money is shared out when the ledger is born. Nothing creates or destroys it afterwards.
- The ledger keeps what each source created and each sink destroyed, and can add up every account
  against those totals.

```mermaid
flowchart TB
  go["The owner runs the proof"] --> start["Accounts are opened.<br/>All money is shared out once"]
  start --> op["An operation arrives: one or more movements"]
  op --> kind["Transfer of money or goods,<br/>named source that creates a good,<br/>named sink that destroys one"]
  kind --> ok{"Does each account hold enough?"}
  ok -->|yes| apply["All is applied at once,<br/>creations and destructions are counted"]
  ok -->|no| no["The whole operation is refused,<br/>nothing moves"]
  apply --> check{"Sum of accounts =<br/>birth + created - destroyed?"}
  no --> check
  check -->|yes, after a million operations| win["Proven"]
  check -->|no| fail["It is a bug:<br/>the program stops and says so"]
```

## Rejected

- One movement at a time: simpler, but a sale could stay half done.
- Negative balances for debts: a debt will be a contract between two parties.
- One account per currency or good: more accounts and links to keep, for no rule that needs it.

## Consequences

- Each rule that creates or destroys goods adds its own source or sink.
- The ledger joins the world, and its photos, with the first rule that moves goods.
