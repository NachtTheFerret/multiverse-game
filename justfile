set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

set dotenv-load

# The local database of compose.yaml, unless the environment names another
export DATABASE_URL := env_var_or_default("DATABASE_URL", "postgres://postgres:postgres@127.0.0.1:5432/multiverse")
export PHOTO_DIR := env_var_or_default("PHOTO_DIR", "photos")

# Full check, run locally and by CI
check: check-rust check-web

check-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

check-web:
    pnpm check

# Start the local database
db:
    docker compose up -d --wait

# Import a folder of content files into the database
import folder="content/trial" *flags:
    cargo run -p server -- import {{folder}} {{flags}}

# Show the imported world on ws://127.0.0.1:4000/ws
serve:
    cargo run -p server -- serve

# Open the inspector on http://localhost:5173 (the server must run)
web:
    pnpm --filter @multiverse/web dev

# Browser journeys: they import the trial content and start the server and the page
e2e:
    pnpm --filter @multiverse/e2e e2e

# Rewrite the TypeScript types after changing a message
types $UPDATE_TYPES="1":
    cargo test -p protocol

# Run the lab, for example `just lab proof 42`
lab *args:
    cargo run --release -p lab -- {{args}}

# Compare two folders of content, for example `just compare content/trial /tmp/changed 100`
compare *args:
    cargo run --release -p lab -- compare {{args}}

# Prove that a world replays identically, even when stopped halfway
proof:
    cargo run --release -p lab -- proof
