set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Full check, run locally and by CI
check: check-rust check-web

check-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

check-web:
    pnpm check

# Run the lab, for example `just lab proof 42`
lab *args:
    cargo run --release -p lab -- {{args}}

# Prove that a world replays identically, even when stopped halfway
proof:
    cargo run --release -p lab -- proof

# Prove that the accounts add up after a million random operations
accounts:
    cargo run --release -p lab -- accounts

# Prove that ore of the belt becomes metal on a planet
matter:
    cargo run --release -p lab -- matter

# Watch a year of prices, wages and posts
economy:
    cargo run --release -p lab -- economy

# Prove that inhabitants live a year without anyone getting stuck
people:
    cargo run --release -p lab -- people

# Prove that a world takes arrivals and departures during its life
changes:
    cargo run --release -p lab -- changes

# Two worlds, the ore mine cut in half in one.
market:
    cargo run --release -p lab -- market

# Ten years of the world with money.
decade:
    cargo run --release -p lab -- decade
