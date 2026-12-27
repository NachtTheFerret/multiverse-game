set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Full check, run locally and by CI
check: check-rust check-web

check-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

check-web:
    pnpm check

# Run the lab
lab:
    cargo run -p lab
