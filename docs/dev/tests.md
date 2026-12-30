# Tests

| Kind                  | Where                                        | Run by            |
| --------------------- | -------------------------------------------- | ----------------- |
| Rust unit             | sibling file (`market/tests.rs`)             | `just check-rust` |
| World-wide            | `tests/` of the crate: replay, totals, bounds | `just check-rust` |
| TypeScript            | `*.test.ts` beside the file (Vitest)         | `just check-web`  |
| Long campaigns        | run apart, not in CI                         | to be defined     |
| End to end            | `apps/e2e` (Playwright)                      | `just e2e`, CI    |

Thresholds of a campaign are set before it runs, never after seeing its results.

Browser journeys live in `apps/e2e` (`just e2e`, needs the database). Install the browser once
with `pnpm --filter @multiverse/e2e exec playwright install chromium`, or set `CHROMIUM_PATH` to
one already installed.

Each step ends with scenarios, from simple to tangled (`crates/content/tests/scenarios`). Their
expected results follow the decisions of the owner and are written before running; later steps
replay them. A scenario of a rule not built yet is ignored with its reason. `settings.rs` changes each field
of the content files one by one: a new field needs its case there.

## Comparing two settings

To see what a change of settings does, copy `content/trial`, change a figure and run
`just compare content/trial <the copy>`, with a number of years (10) and of worlds (3) if wanted.
Both sides live with the same chance. The report, `target/lab/compare.html`, lists the settings that
differ, then the average of each value in years 1, 10 and the last one, its lowest and highest, the
link that pushed it the most and how often each entity acted. It draws the first year of the first
world, shows which objectives of the copy each side holds to, and ends with the
values that changed by five points or more in the last year and the acts whose yearly count
changed.
Write a new entity at the end of `world.toml`, or the two sides draw their chance differently.
On each pull request, CI compares the trial content of the base with that of the branch over ten
years and keeps the report as the `comparison` file of the run. A missed objective fails nothing.

On each pull request, CI also times a day of the lab (`lab day`, 5,000 people, then `lab day 5000
acts`, where each does an act) on the base and on the branch, and fails when the branch is more than
15 % slower on either
(`scripts/check-day-time.sh <folder of the base>` does the same here). A change that must cost more
raises the limit in that script and says why.

Each folder of content has its own `objectives.toml`, which is not content: the loader leaves it
out. It holds `[[objective]]` tables, each with a `name` shown in the report and a `measure` with its
bound. An act, a property or an entity it names that the content does not have is refused.

| `measure` | Fields | Holds when |
| --- | --- | --- |
| `acts_a_year` | `acts`, `at_most` | the one who does these acts the most does them that often a year or less |
| `acts_in_all` | `acts`, `at_least` | everyone together does these acts that often a year or more |
| `share_beyond` | `beyond`, `at_most_percent` | no bar spends more of its days that far from zero |
| `days_to_extreme` | `from`, `to`, `at_least` | no bar goes from within `from` of zero to `to` in fewer days |
| `spread` | `property`, `of`, `at_least` | the averages over the run of those named are that far apart |
| `swing` | `property`, `of`, `at_least` | the yearly average of each of them still changes by that much in the second half |

A group counts as one, and has done an act as many times as one of its members did it on average, counted whole upwards.
