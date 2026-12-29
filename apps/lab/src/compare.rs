//! Lives the same world twice, with the settings as they are and as they would be, with the same
//! chance, and writes what differs.

mod changes;
pub mod measure;
mod page;

use std::fs;
use std::path::{Path, PathBuf};

use content::compile::IdBook;
use thiserror::Error;

use measure::Measures;

const YEARS: u32 = 10;
const SEEDS: u32 = 3;

/// Why two settings could not be compared.
#[derive(Debug, Error)]
pub enum CompareError {
    /// A folder of content is refused.
    #[error(transparent)]
    Content(#[from] content::ContentError),
    /// A day could not be computed.
    #[error(transparent)]
    Day(#[from] sim::region::EntityError),
    /// The report could not be written.
    #[error("cannot write {path}: {source}")]
    Write {
        /// Where it was to be written.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
}

/// What to compare and for how long.
#[derive(Debug)]
pub struct Asked<'a> {
    /// The folder of content as it is.
    pub before: &'a Path,
    /// The folder of content as it would be.
    pub after: &'a Path,
    /// How many years each world lives.
    pub years: u32,
    /// How many worlds of each, each with its own chance.
    pub seeds: u32,
}

impl<'a> Asked<'a> {
    /// What the words after `compare` ask: two folders, then the years and the worlds if wanted.
    pub fn read(words: &[&'a str]) -> Option<Self> {
        let [before, after, ref rest @ ..] = words[..] else {
            return None;
        };
        let number = |at: usize, or| {
            let written = rest.get(at).map_or(Ok(or), |word| word.parse::<u32>());
            written.ok().filter(|&number| number > 0)
        };
        if rest.len() > 2 {
            return None;
        }
        Some(Self {
            before: Path::new(before),
            after: Path::new(after),
            years: number(0, YEARS)?,
            seeds: number(1, SEEDS)?,
        })
    }
}

// Both sides are compiled with one book, so that chance falls the same on them.
fn both(asked: &Asked<'_>) -> Result<(Measures, Measures), CompareError> {
    let mut book = IdBook::default();
    let mut measure = |folder| measure::measure(folder, &mut book, asked.years, asked.seeds);
    Ok((measure(asked.before)?, measure(asked.after)?))
}

/// Lives the worlds, writes the report to `report` and says where.
pub fn run(asked: &Asked<'_>, report: &Path) -> Result<String, CompareError> {
    let (before, after) = both(asked)?;
    let failed = |source| CompareError::Write {
        path: report.to_owned(),
        source,
    };
    if let Some(folder) = report.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let changed = changes::changes(asked.before, asked.after);
    fs::write(report, page::page(asked, &changed, &before, &after)).map_err(failed)?;
    Ok(format!("report written to {}", report.display()))
}

#[cfg(test)]
mod tests;
