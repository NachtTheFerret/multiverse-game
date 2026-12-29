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
    /// How many times a year these acts are done, by everyone together: a world where nothing
    /// happens keeps to every other bound.
    ActsInAll {
        /// The acts counted, by name.
        acts: Vec<String>,
        /// The fewest that holds.
        at_least: f64,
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
    /// How far apart the lowest and the highest average of a property over the run are, among
    /// the entities named.
    Spread {
        /// The property.
        property: String,
        /// The entities compared, by name.
        of: Vec<String>,
        /// The fewest points that holds.
        at_least: f64,
    },
    /// How much the yearly average of a property still changes in the second half of the run,
    /// for the one named that changes the least.
    Swing {
        /// The property.
        property: String,
        /// The entities looked at, by name.
        of: Vec<String>,
        /// The fewest points that holds.
        at_least: f64,
    },
}

impl Bound {
    /// The acts it counts.
    pub fn acts(&self) -> &[String] {
        match self {
            Self::ActsAYear { acts, .. } | Self::ActsInAll { acts, .. } => acts,
            _ => &[],
        }
    }

    /// The property it looks at and among whom, when it names them.
    pub fn compared(&self) -> Option<(&str, &[String])> {
        match self {
            Self::Spread { property, of, .. } | Self::Swing { property, of, .. } => {
                Some((property, of))
            }
            _ => None,
        }
    }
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
        let named = |property: &str, of: &[String]| -> Vec<&Series> {
            of.iter()
                .filter_map(|who| measures.values.get(&(who.clone(), property.to_owned())))
                .collect()
        };
        // Thousandths to points, far below what a float holds exactly.
        let points = |thousandths: i64| thousandths as f64 / 1_000.0;
        let at_least_of = |found: Option<i64>, at_least: f64| match found {
            Some(found) => (decimal(points(found)), points(found) >= at_least),
            None => ("—".to_owned(), false),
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
            Bound::ActsInAll { acts, at_least } => {
                let done = measures.acts.iter();
                let done: u64 = done
                    .filter(|((_, act), _)| acts.contains(act))
                    .map(|(_, count)| count)
                    .sum();
                // Both are far below what a float holds exactly.
                let a_year = done as f64 / asked_years.max(1) as f64;
                (decimal(a_year), a_year >= *at_least)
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
            Bound::Spread {
                property,
                of,
                at_least,
            } => {
                let means: Vec<_> = named(property, of)
                    .iter()
                    .filter_map(|series| series.mean())
                    .collect();
                let apart = means.iter().max().zip(means.iter().min());
                let apart = apart.filter(|_| means.len() > 1);
                at_least_of(apart.map(|(high, low)| high - low), *at_least)
            }
            Bound::Swing {
                property,
                of,
                at_least,
            } => {
                // Each of them moves, or the bound is missed: one alone would hide the others.
                let found = named(property, of);
                let swings: Option<Vec<_>> = found.iter().map(|series| series.swing()).collect();
                let swings = swings.filter(|_| found.len() == of.len());
                at_least_of(swings.and_then(|all| all.into_iter().min()), *at_least)
            }
        }
    }
}

fn decimal(number: f64) -> String {
    format!("{number:.1}").replace('.', ",")
}

#[cfg(test)]
mod tests;
