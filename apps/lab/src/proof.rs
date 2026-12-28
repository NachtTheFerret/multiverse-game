//! Proof that a world replays identically, run by hand.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sim::id::RegionId;
use sim::photo::{self, PhotoError, Photos};
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_YEAR};
use sim::world::World;
use thiserror::Error;

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum ProofError {
    /// The halfway photo could not be written or read back.
    #[error("cannot use the photo file: {0}")]
    File(#[from] io::Error),
    /// The halfway photo was refused.
    #[error(transparent)]
    Photo(#[from] PhotoError),
    /// The two ways of running the world did not end the same.
    #[error("FAILED: the worlds differ, straight {straight}, resumed {resumed}")]
    Differ {
        /// Fingerprint of the run in one go.
        straight: String,
        /// Fingerprint of the run stopped halfway.
        resumed: String,
    },
}

/// Runs a world twice, in one go and stopped halfway, and returns the report if both agree.
/// `start` gives the world at its birth; halfway it goes through photo files in `folder`.
pub fn run(start: &World, years: u64, folder: &Path) -> Result<String, ProofError> {
    let end = GameTime::from_seconds(years * SECONDS_PER_YEAR);
    let halfway = GameTime::from_seconds(end.seconds() / 2);

    let mut straight = start.clone();
    straight.run_until(end);

    let mut first_half = start.clone();
    first_half.run_until(halfway);
    write(&photo::take(&first_half), folder)?;
    let regions: Vec<_> = first_half.regions().map(Region::id).collect();
    // Dropped so that the second half can only come from the files.
    drop(first_half);
    let mut resumed = photo::load(&read(folder, &regions)?)?;
    resumed.run_until(end);

    let expected = compare(&straight, &resumed)?;
    Ok(format!(
        "{years} years, {events} events, {regions} region(s)\n\
         in one go:           {expected}\n\
         stopped and resumed: {expected}\n\
         PASSED: both worlds are identical",
        events = straight.events_applied(),
        regions = regions.len(),
    ))
}

fn region_file(folder: &Path, region: RegionId) -> PathBuf {
    folder.join(format!("region-{}.photo", region.number()))
}

fn write(photos: &Photos, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join("core.photo"), &photos.core)?;
    for (&region, photo) in &photos.regions {
        fs::write(region_file(folder, region), photo)?;
    }
    Ok(())
}

fn read(folder: &Path, regions: &[RegionId]) -> io::Result<Photos> {
    Ok(Photos {
        core: fs::read(folder.join("core.photo"))?,
        regions: regions
            .iter()
            .map(|&region| Ok((region, fs::read(region_file(folder, region))?)))
            .collect::<io::Result<_>>()?,
    })
}

// Returns the fingerprint the two worlds share.
fn compare(straight: &World, resumed: &World) -> Result<String, ProofError> {
    let straight = photo::fingerprint(straight);
    let resumed = photo::fingerprint(resumed);
    if straight != resumed {
        return Err(ProofError::Differ { straight, resumed });
    }
    Ok(straight)
}

#[cfg(test)]
mod tests;
