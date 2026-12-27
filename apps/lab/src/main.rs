//! Runs worlds at accelerated speed, measures them and writes a report.

mod accounts;
mod changes;
mod economy;
mod market;
mod matter;
mod people;
mod proof;

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: lab <proof|accounts|matter|people|changes|economy|market|decade> [seed]";
const DEFAULT_SEED: u64 = 42;
const YEARS: u64 = 100;
const OPERATIONS: u64 = 1_000_000;
const MATTER_DAYS: u64 = 364;
const PEOPLE_DAYS: u64 = 364;
const DECADE_DAYS: u64 = 3_640;
const CONTENT: &str = "content";
const PHOTO_PATH: &str = "target/lab/halfway.photo";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, seed) = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [
            command @ ("proof" | "accounts" | "matter" | "people" | "changes" | "economy"
            | "market" | "decade"),
        ] => (command, Ok(DEFAULT_SEED)),
        [
            command @ ("proof" | "accounts" | "matter" | "people" | "changes" | "economy"
            | "market" | "decade"),
            seed,
        ] => (command, seed.parse()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(seed) = seed else {
        eprintln!("the seed must be a whole number from 0\n{USAGE}");
        return ExitCode::FAILURE;
    };
    match command {
        "accounts" => report(accounts::run(seed, OPERATIONS)),
        "matter" => report(matter::run(seed, MATTER_DAYS, Path::new(CONTENT))),
        "people" => report(people::run(seed, PEOPLE_DAYS, Path::new(CONTENT))),
        "economy" => report(economy::run(seed, PEOPLE_DAYS, Path::new(CONTENT))),
        "market" => report(market::run(seed, Path::new(CONTENT))),
        "decade" => report(economy::run(seed, DECADE_DAYS, Path::new(CONTENT))),
        "changes" => report(changes::run(seed, PEOPLE_DAYS, Path::new(CONTENT))),
        _ => report(proof::run(
            seed,
            YEARS,
            Path::new(CONTENT),
            Path::new(PHOTO_PATH),
        )),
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
