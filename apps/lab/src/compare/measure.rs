//! What is measured on a world while it lives.

use std::collections::BTreeMap;
use std::path::Path;

use content::compile::IdBook;
use sim::catalog::Catalog;
use sim::catalog::records::PropertyKind;
use sim::id::{Id, RegionId};
use sim::region::Region;
use sim::region::entity::{Entity, Fact};
use sim::world::World;

use super::CompareError;
use super::objectives::{Bound, Objective};

// Reasons move slowly, and reading them every day would double the time of a run.
const DAYS_BETWEEN_REASONS: u64 = 7;
// The first world's chance; the next ones count up from it.
const FIRST_SEED: u64 = 42;
const DAYS_PER_YEAR: u16 = 364;

/// The name of an entity and of one of its properties.
pub type Place = (String, String);

/// What one value did, over every seed. Values are in thousandths.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Series {
    /// For each year, the sum of the value of each day and how many days were added.
    pub years: Vec<(i128, u64)>,
    /// The lowest it was.
    pub lowest: i64,
    /// The highest it was.
    pub highest: i64,
    /// The value of each day of the first year of the first world, to draw it.
    pub first_year: Vec<i64>,
    /// For an objective, by its rank: the days spent beyond its bound, or the fewest days taken
    /// to reach it. Bars only.
    pub marks: BTreeMap<usize, u64>,
    /// For each link that pushed it, the points pushed on the days looked at, either way.
    pub pushed: BTreeMap<String, i128>,
}

impl Series {
    /// The average of a year, counted from 1, in thousandths.
    pub fn average(&self, year: usize) -> Option<i64> {
        let &(sum, days) = self.years.get(year.checked_sub(1)?)?;
        let average = sum.checked_div(i128::from(days))?;
        i64::try_from(average).ok()
    }

    /// How many days it was read.
    pub fn days(&self) -> u64 {
        self.years.iter().map(|&(_, days)| days).sum()
    }

    /// The average of the whole run, in thousandths.
    pub fn mean(&self) -> Option<i64> {
        let sum: i128 = self.years.iter().map(|&(sum, _)| sum).sum();
        let average = sum.checked_div(i128::from(self.days()))?;
        i64::try_from(average).ok()
    }

    /// How far apart the yearly averages of the second half of the run are, in thousandths.
    pub fn swing(&self) -> Option<i64> {
        let later = self.years.len() / 2 + 1..=self.years.len();
        let averages: Vec<_> = later.filter_map(|year| self.average(year)).collect();
        let (high, low) = averages.iter().max().zip(averages.iter().min())?;
        Some(high - low)
    }

    /// The link that pushed it the most.
    pub fn main_cause(&self) -> Option<&str> {
        let most = self.pushed.iter().max_by_key(|&(_, &points)| points);
        most.filter(|&(_, &points)| points > 0)
            .map(|(name, _)| name.as_str())
    }
}

/// What the worlds of one folder of content did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Measures {
    /// Each value of each entity.
    pub values: BTreeMap<Place, Series>,
    /// How many times each entity acted, over every seed, by the name of the entity and of the act.
    pub acts: BTreeMap<(String, String), u64>,
}

/// Lives `seeds` worlds of a folder of content for `years` years each. Chance is drawn from the
/// identifiers, so two sides to compare share one `book`: a name keeps its identifier in both.
pub fn measure(
    folder: &Path,
    book: &mut IdBook,
    (years, seeds): (u32, u32),
    objectives: &[Objective],
) -> Result<Measures, CompareError> {
    let file = content::read_folder(folder)?;
    let catalog = content::compile::compile(&file, book)?;
    let mut measures = Measures::default();
    for seed in 0..seeds {
        let mut world = World::new(FIRST_SEED + u64::from(seed));
        let now = world.now();
        content::world::populate(&file, &catalog, world.region_mut(RegionId::default()), now)?;
        let asked = Lived {
            years,
            drawn: seed == 0,
            objectives,
        };
        live(&mut world, &catalog, &asked, &mut measures)?;
    }
    Ok(measures)
}

// How one world is lived and looked at.
struct Lived<'a> {
    years: u32,
    // Whether its first year is the one drawn.
    drawn: bool,
    objectives: &'a [Objective],
}

fn live(
    world: &mut World,
    catalog: &Catalog,
    asked: &Lived<'_>,
    measures: &mut Measures,
) -> Result<(), CompareError> {
    // The last day each bar was near zero, for each objective that times a rise.
    let mut calm: BTreeMap<(usize, Place), u64> = BTreeMap::new();
    let mut groups = GroupActs::default();
    let per_year = catalog
        .rules()
        .map_or(DAYS_PER_YEAR, |rules| rules.days_per_year);
    for day in 0..u64::from(asked.years) * u64::from(per_year) {
        world.pass_day(catalog)?;
        let now = world.now();
        let year = usize::try_from(day / u64::from(per_year)).expect("fewer years than memory");
        let Some(region) = world.region(RegionId::default()) else {
            continue;
        };
        for (id, property, value) in region.values_read(catalog)? {
            let Some(property_row) = catalog.property(property) else {
                continue;
            };
            let key = (name(region, id), property_row.name.clone());
            let bar = property_row.kind != PropertyKind::Number;
            let value = value.thousandths();
            let series = measures
                .values
                .entry(key.clone())
                .or_insert_with(|| Series {
                    lowest: value,
                    highest: value,
                    ..Series::default()
                });
            if series.years.len() <= year {
                series.years.resize(year + 1, (0, 0));
            }
            series.years[year].0 += i128::from(value);
            series.years[year].1 += 1;
            series.lowest = series.lowest.min(value);
            series.highest = series.highest.max(value);
            if bar {
                mark(series, &mut calm, &key, asked.objectives, day, value);
            }
            if asked.drawn && year == 0 {
                series.first_year.push(value);
            }
            if day % DAYS_BETWEEN_REASONS == 0 {
                for push in region.pushes(catalog, id, property)? {
                    let Some(link) = catalog.links().find(|link| link.id == push.link) else {
                        continue;
                    };
                    let points = push.amount.plus(push.worn).thousandths().unsigned_abs();
                    // The strength is shown with the name: « Heat (+20) ».
                    let coefficient = link.coefficient.to_string();
                    let sign = if coefficient.starts_with('-') {
                        ""
                    } else {
                        "+"
                    };
                    let cause = format!("{} ({sign}{coefficient})", link.name);
                    *series.pushed.entry(cause).or_default() += i128::from(points);
                }
            }
        }
        // The facts of the day are never already counted away: the day is the newest there is.
        // The fact of a group is from the first day of its stretch and gains members after it.
        for fact in region.facts() {
            if fact.members.is_none() && fact.at != now {
                continue;
            }
            let Some(act) = catalog.profile(fact.act_profile_id) else {
                continue;
            };
            if let Some(members) = fact.members {
                groups.note(fact.id, fact.actor_id, &act.name, members);
            } else {
                let key = (name(region, fact.actor_id), act.name.clone());
                *measures.acts.entry(key).or_default() += 1;
            }
        }
    }
    if let Some(region) = world.region(RegionId::default()) {
        for (actor, act, members) in groups.done() {
            let Some(group) = region.group(actor) else {
                continue;
            };
            let key = (name(region, actor), act);
            *measures.acts.entry(key).or_default() += times(members, group.headcount);
        }
    }
    Ok(())
}

// The members of each group who did each act, as its facts tell them.
#[derive(Default)]
struct GroupActs {
    // How many each fact had told the last time it was read.
    told: BTreeMap<Id<Fact>, u32>,
    members: BTreeMap<(Id<Entity>, String), u64>,
}

impl GroupActs {
    // Read again each day: only those the fact gained since are new.
    fn note(&mut self, fact: Id<Fact>, actor: Id<Entity>, act: &str, members: u32) {
        let had = self.told.insert(fact, members).unwrap_or(0);
        let done = self.members.entry((actor, act.to_owned())).or_default();
        *done += u64::from(members.saturating_sub(had));
    }

    fn done(self) -> impl Iterator<Item = (Id<Entity>, String, u64)> {
        self.members
            .into_iter()
            .map(|((actor, act), members)| (actor, act, members))
    }
}

// How many times a group has acted: as many as one of its members did on average, counted whole
// upwards so that what a few of them did is not lost.
fn times(members: u64, headcount: u32) -> u64 {
    members.div_ceil(u64::from(headcount.max(1)))
}

// Notes what the objectives ask of one day of one bar, its value in thousandths.
fn mark(
    series: &mut Series,
    calm: &mut BTreeMap<(usize, Place), u64>,
    key: &Place,
    objectives: &[Objective],
    day: u64,
    value: i64,
) {
    let far = |points: i64| value.unsigned_abs() >= points.unsigned_abs() * 1_000;
    for (at, objective) in objectives.iter().enumerate() {
        match objective.bound {
            Bound::ShareBeyond { beyond, .. } => {
                *series.marks.entry(at).or_default() += u64::from(far(beyond));
            }
            Bound::DaysToExtreme { from, to, .. } => {
                if value.unsigned_abs() <= from.unsigned_abs() * 1_000 {
                    calm.insert((at, key.clone()), day);
                } else if far(to)
                    && let Some(left) = calm.remove(&(at, key.clone()))
                {
                    let took = day - left;
                    let fastest = series.marks.entry(at).or_insert(took);
                    *fastest = (*fastest).min(took);
                }
            }
            Bound::ActsAYear { .. }
            | Bound::ActsInAll { .. }
            | Bound::Spread { .. }
            | Bound::Swing { .. } => {}
        }
    }
}

fn name(region: &Region, id: Id<Entity>) -> String {
    let entity = region.entity(id).ok();
    entity
        .and_then(|entity| entity.name.clone())
        .unwrap_or_else(|| "?".to_owned())
}

#[cfg(test)]
mod tests;
