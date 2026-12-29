//! Lives the same world twice, with the settings as they are and as they would be, with the same
//! chance, and writes what differs.

pub mod measure;
mod page;

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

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

/// Lives the worlds, writes the report to `report` and says where.
pub fn run(asked: &Asked<'_>, report: &Path) -> Result<String, CompareError> {
    let measure = |folder| measure::measure(folder, asked.years, asked.seeds);
    let before = measure(asked.before)?;
    let after = measure(asked.after)?;
    let failed = |source| CompareError::Write {
        path: report.to_owned(),
        source,
    };
    if let Some(folder) = report.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    fs::write(report, page::page(asked, &before, &after)).map_err(failed)?;
    Ok(format!("report written to {}", report.display()))
}
