//! Runs worlds at accelerated speed, measures them and writes a report.

mod proof;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: lab proof [seed]";
const DEFAULT_SEED: u64 = 42;
const YEARS: u64 = 100;
const PHOTO_PATH: &str = "target/lab/halfway.photo";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["proof"] => Ok(DEFAULT_SEED),
        ["proof", seed] => seed.parse(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(seed) = seed else {
        eprintln!("the seed must be a whole number from 0\n{USAGE}");
        return ExitCode::FAILURE;
    };
    match proof::run(seed, YEARS, Path::new(PHOTO_PATH)) {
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
