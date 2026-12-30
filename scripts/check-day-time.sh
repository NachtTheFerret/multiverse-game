#!/usr/bin/env bash
# Times a day of the lab on the base and on the branch, on the same machine, and fails when the
# branch is slower than the base by more than the limit. Usage: check-day-time.sh <base folder>
set -euo pipefail

base=${1:?"usage: check-day-time.sh <folder of the base>"}
# Above the noise of a shared runner. A change that must cost more raises it, and says why.
limit_percent=15
runs=3

build() {
  cargo build --release -p lab --manifest-path "$1/Cargo.toml" --target-dir "$2" >&2
}

# The fastest median of a few runs, in milliseconds: what disturbs a machine only slows it down.
best() {
  local lab=$1
  shift
  for _ in $(seq "$runs"); do
    "$lab" day "$@" | sed -n 's/.*median \([0-9]*\)\.\([0-9]*\) s.*/\1\2/p'
  done | sort -n | head -1 | sed 's/^0*//'
}

# compare <name> [arguments of `lab day`]
compare() {
  local name=$1 before after
  shift
  before=$(best target/base/release/lab "$@")
  after=$(best target/release/lab "$@")
  # Without both times there is nothing to compare: what the lab prints has changed.
  if [[ -z $before || -z $after ]]; then
    echo "no time read from \`lab day\`" >&2
    exit 1
  fi
  echo "$name: base ${before} ms, branch ${after} ms, limit +${limit_percent} %"
  if ((after * 100 > before * (100 + limit_percent))); then
    echo "$name got slower than the limit allows" >&2
    slower=1
  fi
}

build "$base" target/base
build . target
slower=0
compare "a day"
# A base from before this measure cannot take it.
if target/base/release/lab day 10 acts >/dev/null 2>&1; then
  compare "a day of acts" 5000 acts
else
  echo "a day of acts: not measured, the base does not know it"
fi
exit "$slower"
