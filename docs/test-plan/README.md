# Test plan

One file per use case, created with the code that brings it. One row per idea, citing its test.
It covers orders and screens; the simulated world is checked by replay, exact totals and
thresholds (see [tests](../dev/tests.md)).

| Code | Condition               | Examples                                  |
| ---- | ----------------------- | ----------------------------------------- |
| N    | Nominal                 | The expected case, with valid data        |
| B    | Bounds                  | 0, the exact maximum, the maximum + 1     |
| I    | Invalid or forged input | Wrong format, unknown id                  |
| P    | Dependency down         | Database, server seen from the browser    |
| X    | Interruption or restart | A client that leaves, a stopped process   |
| C    | Concurrency             | Orders at the same time, several tabs     |
| E    | Environment             | New clone, production, browsers           |
| S    | Security                | Rights, injection, knowledge leaks        |

Statuses: **covered**, **partial**, **missing**, **defect**, **manual**, **CI only**,
**by construction**.
