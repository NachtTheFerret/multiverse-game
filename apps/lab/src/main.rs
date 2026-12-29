//! Runs worlds at accelerated speed, measures them and writes a report.

mod compare;
mod day;
mod proof;

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

use sim::id::RegionId;
use sim::world::World;

const USAGE: &str =
    "usage: lab proof [seed] | lab day [people] | lab compare <before> <after> [years] [seeds]";
const REPORT: &str = "target/lab/compare.html";
const COMPARE_YEARS: u32 = 10;
const COMPARE_SEEDS: u32 = 3;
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
    if let ["compare", before, after, ref rest @ ..] = words[..] {
        return compare_two(before, after, rest);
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

fn compare_two(before: &str, after: &str, rest: &[&str]) -> ExitCode {
    let number = |at: usize, or| {
        let asked = rest.get(at).map_or(Ok(or), |word| word.parse::<u32>());
        asked.ok().filter(|&number| number > 0)
    };
    let years = number(0, COMPARE_YEARS);
    let seeds = number(1, COMPARE_SEEDS);
    let (Some(years), Some(seeds), ..=2) = (years, seeds, rest.len()) else {
        eprintln!("the years and the seeds must be whole numbers from 1\n{USAGE}");
        return ExitCode::FAILURE;
    };
    let asked = compare::Asked {
        before: Path::new(before),
        after: Path::new(after),
        years,
        seeds,
    };
    report(compare::run(&asked, Path::new(REPORT)))
}

fn time_a_day(rest: &[&str]) -> ExitCode {
    let people = match rest {
        [] => Ok(DEFAULT_PEOPLE),
        [people] => people.parse(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match people {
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
    let now = world.now();
    content::world::populate(&file, &catalog, world.region_mut(RegionId::default()), now)?;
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
