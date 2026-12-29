//! What is measured on a world while it lives.

use std::collections::BTreeMap;
use std::path::Path;

use content::compile::IdBook;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::Region;
use sim::region::entity::Entity;
use sim::world::World;

use super::CompareError;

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
    years: u32,
    seeds: u32,
) -> Result<Measures, CompareError> {
    let file = content::read_folder(folder)?;
    let catalog = content::compile::compile(&file, book)?;
    let mut measures = Measures::default();
    for seed in 0..seeds {
        let mut world = World::new(FIRST_SEED + u64::from(seed));
        let now = world.now();
        content::world::populate(&file, &catalog, world.region_mut(RegionId::default()), now)?;
        live(&mut world, &catalog, years, seed == 0, &mut measures)?;
    }
    Ok(measures)
}

fn live(
    world: &mut World,
    catalog: &Catalog,
    years: u32,
    drawn: bool,
    measures: &mut Measures,
) -> Result<(), CompareError> {
    let per_year = catalog
        .rules()
        .map_or(DAYS_PER_YEAR, |rules| rules.days_per_year);
    for day in 0..u64::from(years) * u64::from(per_year) {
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
            let value = value.thousandths();
            let series = measures.values.entry(key).or_insert_with(|| Series {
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
            if drawn && year == 0 {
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
        for fact in region.facts().filter(|fact| fact.at == now) {
            let Some(act) = catalog.profile(fact.act_profile_id) else {
                continue;
            };
            let key = (name(region, fact.actor_id), act.name.clone());
            *measures.acts.entry(key).or_default() += 1;
        }
    }
    Ok(())
}

fn name(region: &Region, id: Id<Entity>) -> String {
    let entity = region.entity(id).ok();
    entity
        .and_then(|entity| entity.name.clone())
        .unwrap_or_else(|| "?".to_owned())
}

#[cfg(test)]
mod tests;
