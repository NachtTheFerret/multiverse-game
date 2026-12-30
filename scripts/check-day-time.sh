#!/usr/bin/env bash
# Times a day of the lab on the base and on the branch, on the same machine, and fails when the
# branch is slower than the base by more than the limit. Usage: check-day-time.sh <base folder>
set -euo pipefail

base=${1:?"usage: check-day-time.sh <folder of the base>"}
# Above the noise of a shared runner. A change that must cost more raises it, and says why.
limit_percent=15
runs=3

# The fastest median of a few runs, in milliseconds: what disturbs a machine only slows it down.
best() {
  cargo build --release -p lab --manifest-path "$1/Cargo.toml" --target-dir "$2" >&2
  for _ in $(seq "$runs"); do
    "$2/release/lab" day | sed -n 's/.*median \([0-9]*\)\.\([0-9]*\) s.*/\1\2/p'
  done | sort -n | head -1 | sed 's/^0*//'
}

before=$(best "$base" target/base)
after=$(best . target)
# Without both times there is nothing to compare: what the lab prints has changed.
if [[ -z $before || -z $after ]]; then
  echo "no time read from \`lab day\`" >&2
  exit 1
fi
echo "a day: base ${before} ms, branch ${after} ms, limit +${limit_percent} %"
if ((after * 100 > before * (100 + limit_percent))); then
  echo "the day got slower than the limit allows" >&2
  exit 1
fi
