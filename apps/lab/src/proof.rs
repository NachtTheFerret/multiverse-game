//! Proof that a world replays identically, run by hand.

use std::fs;
use std::io;
use std::path::Path;

use content::ContentError;
use sim::matter::setup::SetupError;
use sim::photo::{self, PhotoError};
use sim::time::{GameTime, SECONDS_PER_YEAR};
use sim::world::World;
use thiserror::Error;

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum ProofError {
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// The world refused the content.
    #[error(transparent)]
    Setup(#[from] SetupError),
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
pub fn run(seed: u64, years: u64, content: &Path, photo_path: &Path) -> Result<String, ProofError> {
    let setup = content::load(content)?;
    let end = GameTime::from_seconds(years * SECONDS_PER_YEAR);
    let halfway = GameTime::from_seconds(end.seconds() / 2);

    let mut straight = World::with_matter(seed, setup.clone())?;
    straight.run_until(end);

    let mut first_half = World::with_matter(seed, setup)?;
    first_half.run_until(halfway);
    if let Some(folder) = photo_path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(photo_path, photo::take(&first_half))?;
    // Dropped so that the second half can only come from the file.
    drop(first_half);
    let mut resumed = photo::load(&fs::read(photo_path)?)?;
    resumed.run_until(end);

    let expected = compare(&straight, &resumed)?;
    Ok(format!(
        "seed {seed}, {years} years, {events} events\n\
         in one go:           {expected}\n\
         stopped and resumed: {expected}\n\
         PASSED: both worlds are identical",
        events = straight.events_applied(),
    ))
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
