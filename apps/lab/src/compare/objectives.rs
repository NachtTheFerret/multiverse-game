//! What a world should hold to, written in a file, and whether each side does.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use super::CompareError;
use super::measure::{Measures, Series};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    objective: Vec<Objective>,
}

/// One thing a world should hold to.
#[derive(Debug, Deserialize)]
pub struct Objective {
    /// What it is called in the report.
    pub name: String,
    /// What is measured and the bound it keeps to.
    #[serde(flatten)]
    pub bound: Bound,
}

/// What is measured, and the bound. Values are in points.
#[derive(Debug, Deserialize)]
#[serde(tag = "measure", rename_all = "snake_case")]
pub enum Bound {
    /// How many times a year the one who does these acts the most does them.
    ActsAYear {
        /// The acts counted, by name.
        acts: Vec<String>,
        /// The most that holds.
        at_most: f64,
    },
    /// The share of the days a bar spends this far from zero or further, for the worst one.
    ShareBeyond {
        /// How far from zero.
        beyond: i64,
        /// The most that holds, in percent.
        at_most_percent: f64,
    },
    /// The fewest days a bar took to go from near zero to far from it.
    DaysToExtreme {
        /// Near zero: this far or closer.
        from: i64,
        /// Far from zero: this far or further.
        to: i64,
        /// The fewest days that holds.
        at_least: u64,
    },
}

/// The objectives of a file. No file, no objective.
pub fn read(path: &Path) -> Result<Vec<Objective>, CompareError> {
    let refused = |why: String| CompareError::Objectives {
        path: path.to_owned(),
        why,
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(refused(error.to_string())),
    };
    let file: File = toml::from_str(&text).map_err(|error| refused(error.to_string()))?;
    Ok(file.objective)
}

impl Objective {
    /// What these worlds did, as written in the report, and whether that holds.
    pub fn judge(&self, at: usize, asked_years: u64, measures: &Measures) -> (String, bool) {
        let marks = || {
            let of = |series: &Series| series.marks.get(&at).map(|&mark| (mark, series.days()));
            measures.values.values().filter_map(of)
        };
        match &self.bound {
            Bound::ActsAYear { acts, at_most } => {
                let mut times: BTreeMap<&str, u64> = BTreeMap::new();
                for ((who, act), count) in &measures.acts {
                    if acts.contains(act) {
                        *times.entry(who).or_default() += count;
                    }
                }
                let most = times.values().copied().max().unwrap_or(0);
                // Both are far below what a float holds exactly.
                let a_year = most as f64 / asked_years.max(1) as f64;
                (decimal(a_year), a_year <= *at_most)
            }
            Bound::ShareBeyond {
                at_most_percent, ..
            } => {
                let worst = marks()
                    .map(|(beyond, days)| beyond as f64 * 100.0 / days.max(1) as f64)
                    .fold(0.0, f64::max);
                (format!("{} %", decimal(worst)), worst <= *at_most_percent)
            }
            Bound::DaysToExtreme { at_least, .. } => match marks().map(|(days, _)| days).min() {
                Some(days) => (format!("{days} jours"), days >= *at_least),
                None => ("jamais".to_owned(), true),
            },
        }
    }
}

fn decimal(number: f64) -> String {
    format!("{number:.1}").replace('.', ",")
}

#[cfg(test)]
mod tests;
