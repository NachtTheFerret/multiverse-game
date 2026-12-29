//! Lives the same world twice, with the settings as they are and as they would be, with the same
//! chance, and writes what differs.

mod changes;
pub mod measure;
mod objectives;
mod page;

use std::fs;
use std::path::{Path, PathBuf};

use content::compile::IdBook;
use thiserror::Error;

use measure::Measures;
use objectives::Objective;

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
    /// The file of objectives is refused.
    #[error("cannot read the objectives of {path}: {why}")]
    Objectives {
        /// The file.
        path: PathBuf,
        /// Why.
        why: String,
    },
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
    /// The file of objectives: the one of the content as it would be.
    pub objectives: PathBuf,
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
            objectives: Path::new(after).join(content::OBJECTIVES_FILE),
        })
    }
}

// A name that names nothing would be held to for ever, or judged on nothing: the content as it
// would be must have every one.
fn known(asked: &Asked<'_>, objectives: &[Objective]) -> Result<(), CompareError> {
    let file = content::read_folder(asked.after)?;
    let catalog = content::compile::compile(&file, &mut IdBook::default())?;
    let refused = |why| CompareError::Objectives {
        path: asked.objectives.clone(),
        why,
    };
    for bound in objectives.iter().map(|objective| &objective.bound) {
        for act in bound.acts() {
            let mut profiles = catalog.profiles();
            if !profiles.any(|row| &row.name == act && row.trigger_id.is_some()) {
                return Err(refused(format!("no act is named `{act}`")));
            }
        }
        let Some((property, of)) = bound.compared() else {
            continue;
        };
        if !catalog.properties().any(|row| row.name == property) {
            return Err(refused(format!("no property is named `{property}`")));
        }
        let unknown = of
            .iter()
            .find(|&who| !file.entity.iter().any(|entity| &entity.name == who));
        if let Some(who) = unknown {
            return Err(refused(format!("no entity is named `{who}`")));
        }
    }
    Ok(())
}

// Both sides are compiled with one book, so that chance falls the same on them.
fn both(asked: &Asked<'_>, objectives: &[Objective]) -> Result<(Measures, Measures), CompareError> {
    let mut book = IdBook::default();
    let mut measure = |folder| {
        let lived = (asked.years, asked.seeds);
        measure::measure(folder, &mut book, lived, objectives)
    };
    Ok((measure(asked.before)?, measure(asked.after)?))
}

/// Lives the worlds, writes the report to `report` and says where.
pub fn run(asked: &Asked<'_>, report: &Path) -> Result<String, CompareError> {
    let objectives = objectives::read(&asked.objectives)?;
    known(asked, &objectives)?;
    let (before, after) = both(asked, &objectives)?;
    let failed = |source| CompareError::Write {
        path: report.to_owned(),
        source,
    };
    if let Some(folder) = report.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let changed = changes::changes(asked.before, asked.after);
    fs::write(
        report,
        page::page(asked, &changed, &objectives, &before, &after),
    )
    .map_err(failed)?;
    let mut said = format!("report written to {}", report.display());
    let years = u64::from(asked.years) * u64::from(asked.seeds);
    for (at, objective) in objectives.iter().enumerate() {
        let (old, was) = objective.judge(at, years, &before);
        let (new, is) = objective.judge(at, years, &after);
        let word = |met| if met { "met" } else { "missed" };
        let line = format!(
            "{}: {old} {} -> {new} {}",
            objective.name,
            word(was),
            word(is)
        );
        said.push('\n');
        said.push_str(&line);
    }
    Ok(said)
}

#[cfg(test)]
mod tests;
