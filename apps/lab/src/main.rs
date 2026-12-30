//! Runs worlds at accelerated speed, measures them and writes a report.

mod compare;
mod day;
mod proof;

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

use sim::world::World;

const USAGE: &str = "usage: lab proof [seed] | lab day [people [acts]] | lab compare <before> <after> [years] [seeds]";
const REPORT: &str = "target/lab/compare.html";
const DEFAULT_SEED: u64 = 42;
const DEFAULT_PEOPLE: usize = 5_000;
const YEARS: u64 = 100;
const PHOTO_FOLDER: &str = "target/lab/halfway";
const CONTENT: &str = "content/trial";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    if let ["day", ref rest @ ..] = words[..] {
        return time_a_day(rest);
    }
    if let ["compare", ref rest @ ..] = words[..] {
        return compare_two(rest);
    }
    let seed = match words[..] {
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
    match trial_world(seed) {
        Ok(world) => report(proof::run(&world, YEARS, Path::new(PHOTO_FOLDER))),
        Err(error) => report(Err::<String, _>(error)),
    }
}

fn compare_two(words: &[&str]) -> ExitCode {
    let Some(asked) = compare::Asked::read(words) else {
        eprintln!("compare takes two folders, then whole numbers from 1 if wanted\n{USAGE}");
        return ExitCode::FAILURE;
    };
    report(compare::run(&asked, Path::new(REPORT)))
}

fn time_a_day(rest: &[&str]) -> ExitCode {
    let (people, acts) = match rest {
        [] => (Ok(DEFAULT_PEOPLE), false),
        [people] => (people.parse(), false),
        [people, "acts"] => (people.parse(), true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match people {
        Ok(people) if acts => report(day::run_acts(people)),
        Ok(people) => report(day::run(people)),
        Err(_) => {
            eprintln!("the number of people must be a whole number\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

// The proof runs on the trial world, so that it covers regions and not only the clock.
fn trial_world(seed: u64) -> Result<World, content::ContentError> {
    let file = content::read_folder(Path::new(CONTENT))?;
    let catalog = content::compile::compile(&file, &mut Default::default())?;
    let mut world = World::new(seed);
    content::galaxy::populate_world(&file, &catalog, &mut world)?;
    Ok(world)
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
