//! Needs and sources of the content: `needs.toml`.

use std::path::Path;

use serde::Deserialize;
use sim::matter::setup::good;
use sim::people::profile::{NeedId, NeedKind, Rhythm, Satisfaction, Source};

use super::{ContentError, Names, SECONDS_PER_HOUR, read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Needs {
    need: Vec<NeedFile>,
    source: Vec<SourceFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NeedFile {
    name: String,
    take: Option<String>,
    rest_hours: Option<u64>,
    every_hours: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceFile {
    name: String,
    #[serde(default)]
    gives: Vec<String>,
    #[serde(default)]
    removes: Vec<String>,
    #[serde(default)]
    rhythm: Vec<RhythmFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RhythmFile {
    need: String,
    #[serde(default)]
    every: i32,
    #[serde(default)]
    lasts: i32,
}

// What `needs.toml` holds, turned into numbers.
pub(super) struct Loaded {
    pub(super) needs: Vec<NeedKind>,
    pub(super) sources: Vec<Source>,
}

// A duration too long to count is refused by the world as zero is.
fn seconds(hours: u64) -> u64 {
    hours.checked_mul(SECONDS_PER_HOUR).unwrap_or(0)
}

pub(super) fn load_needs(folder: &Path, goods: &Names) -> Result<Loaded, ContentError> {
    let file: Needs = read(folder, "needs.toml")?;
    let need_names = Names::new("need", file.need.iter().map(|need| &need.name))?;
    Names::new("source", file.source.iter().map(|source| &source.name))?;
    let need = |name: &str| need_names.rank(name).map(NeedId::new);

    let mut needs = Vec::new();
    for entry in &file.need {
        let by = match (&entry.take, entry.rest_hours) {
            (Some(name), None) => Satisfaction::Take(good(goods.rank(name)?)),
            (None, Some(hours)) => Satisfaction::Rest {
                lasts: seconds(hours),
            },
            _ => return Err(ContentError::Need(entry.name.clone())),
        };
        needs.push(NeedKind {
            name: entry.name.clone(),
            by,
            every: seconds(entry.every_hours),
        });
    }
    let mut sources = Vec::new();
    for entry in &file.source {
        let all = |names: &[String]| {
            let found = names.iter().map(|name| need(name));
            found.collect::<Result<Vec<_>, _>>()
        };
        let rhythms = entry.rhythm.iter().map(|rhythm| {
            Ok(Rhythm {
                need: need(&rhythm.need)?,
                every: rhythm.every,
                lasts: rhythm.lasts,
            })
        });
        sources.push(Source {
            name: entry.name.clone(),
            gives: all(&entry.gives)?,
            removes: all(&entry.removes)?,
            rhythms: rhythms.collect::<Result<_, ContentError>>()?,
        });
    }
    Ok(Loaded { needs, sources })
}
