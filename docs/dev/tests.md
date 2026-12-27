# Tests

| Kind                  | Where                                        | Run by            |
| --------------------- | -------------------------------------------- | ----------------- |
| Rust unit             | sibling file (`market/tests.rs`)             | `just check-rust` |
| World-wide            | `tests/` of the crate: replay, totals, bounds | `just check-rust` |
| TypeScript            | `*.test.ts` beside the file (Vitest)         | `just check-web`  |
| Long campaigns        | run apart, not in CI                         | to be defined     |
| End to end            | with the first screens (Playwright)          | to be defined     |

Thresholds of a campaign are set before it runs, never after seeing its results.
