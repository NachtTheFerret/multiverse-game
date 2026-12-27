//! Runs worlds at accelerated speed, measures them and writes a report.

mod accounts;
mod proof;

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: lab <proof|accounts> [seed]";
const DEFAULT_SEED: u64 = 42;
const YEARS: u64 = 100;
const OPERATIONS: u64 = 1_000_000;
const PHOTO_PATH: &str = "target/lab/halfway.photo";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, seed) = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [command @ ("proof" | "accounts")] => (command, Ok(DEFAULT_SEED)),
        [command @ ("proof" | "accounts"), seed] => (command, seed.parse()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(seed) = seed else {
        eprintln!("the seed must be a whole number from 0\n{USAGE}");
        return ExitCode::FAILURE;
    };
    if command == "accounts" {
        report(accounts::run(seed, OPERATIONS))
    } else {
        report(proof::run(seed, YEARS, Path::new(PHOTO_PATH)))
    }
}

fn report<E: Display>(result: Result<String, E>) -> ExitCode {
    match result {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
