//! Runs worlds at accelerated speed, measures them and writes a report.

mod proof;

use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

use sim::id::RegionId;
use sim::world::World;

const USAGE: &str = "usage: lab proof [seed]";
const DEFAULT_SEED: u64 = 42;
const YEARS: u64 = 100;
const PHOTO_FOLDER: &str = "target/lab/halfway";
const CONTENT: &str = "content/trial";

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
    match trial_world(seed) {
        Ok(world) => report(proof::run(&world, YEARS, Path::new(PHOTO_FOLDER))),
        Err(error) => report(Err::<String, _>(error)),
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
