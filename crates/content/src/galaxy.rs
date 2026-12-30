//! Puts the systems of the content into a world, and what goes between them.

use std::collections::{BTreeMap, BTreeSet};

use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::Position;
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::value::Value;
use sim::world::{
    Accepted, End, Flow, Gate, Hazard, LIGHT_YEAR, Means, Passage, Schedule, Sizes, Transit, World,
};

use crate::ContentError;
use crate::files::{EntityEntry, File, PassageEntry};
use crate::world::{Rows, access, place};

const HOUR: u64 = 3_600;

/// Adds to the world what it does not hold yet: entities by name, as `populate` does for one
/// region, then passages and ends by their gates. The places of the systems, the means and
/// what crossings read are set as written. Returns how many things it added or changed; on a
/// refusal the world does not change.
pub fn populate_world(
    file: &File,
    catalog: &Catalog,
    world: &mut World,
) -> Result<usize, ContentError> {
    let mut draft = world.clone();
    let now = draft.now();
    if file.more_transits {
        return Err(ContentError::Galaxy(
            "`[transit]` is written twice".to_owned(),
        ));
    }
    let systems = systems(file)?;
    let homes = homes(file, &systems)?;
    once(file)?;
    // What has gone to another system, or is between two, is not born again at home.
    let living: BTreeSet<String> = draft.names().into_iter().map(str::to_owned).collect();
    let mut changed = 0;
    let regions: BTreeSet<_> = systems
        .values()
        .copied()
        .chain([RegionId::default()])
        .collect();
    // Before the trips: how long one accepts to wait is asked as it sets out.
    if let Some(entry) = &file.transit {
        let number = |name: &Option<String>| {
            let found = |name| property(catalog, "transit", name);
            name.as_deref().map(found).transpose()
        };
        let patience = entry.usual_patience.map(|hours| {
            let too_large = || ContentError::TooLarge("transit".to_owned());
            hours.checked_mul(HOUR).ok_or_else(too_large)
        });
        let transit = Transit {
            size: number(&entry.size)?,
            patience: number(&entry.patience)?,
            usual_patience: patience.transpose()?,
        };
        if draft.transit() != transit {
            draft.set_transit(transit);
            changed += 1;
        }
    }
    for region in regions {
        let here = |name: &str| region_of(&homes, name) == region;
        let held = draft.region(region).map(|held| {
            let names = held.all_entities().filter_map(|e| e.name.clone());
            names.collect::<BTreeSet<_>>()
        });
        let gone = |name: &str| {
            living.contains(name) && !held.as_ref().is_some_and(|held| held.contains(name))
        };
        let rows = Rows {
            entity: file
                .entity
                .iter()
                .filter(|e| here(&e.name) && !gone(&e.name))
                .collect(),
            way: file
                .way
                .iter()
                .filter(|w| here(&w.between[0]) && !w.between.iter().any(|end| gone(end)))
                .collect(),
            zone: file
                .zone
                .iter()
                .filter(|z| here(&z.around) && !gone(&z.around))
                .collect(),
        };
        changed += place(&rows, catalog, draft.region_mut(region), now)?;
    }
    for entry in &file.system {
        let too_far = || ContentError::TooLarge(entry.name.clone());
        let metres = |thousandths: i64| {
            let metres = i128::from(thousandths) * i128::from(LIGHT_YEAR) / 1_000;
            i64::try_from(metres).map_err(|_| too_far())
        };
        let at = Position {
            x: metres(entry.x)?,
            y: metres(entry.y)?,
        };
        let region = systems[entry.name.as_str()];
        if draft.star(region) != Some(at) {
            draft.set_star(region, at);
            changed += 1;
        }
    }
    let gate = |draft: &World, by: &str, name: &str| {
        let region = region_of(&homes, name);
        let found = draft.region(region).and_then(|here| {
            let mut all = here.all_entities();
            all.find(|entity| entity.name.as_deref() == Some(name))
        });
        let place = found.ok_or_else(|| unknown(by, "entity", name))?.id;
        Ok::<_, ContentError>(Gate { region, place })
    };
    for entry in &file.passage {
        let by = entry.between.join(" - ");
        let [one, other] = &entry.between;
        let (one, other) = (gate(&draft, &by, one)?, gate(&draft, &by, other)?);
        if draft.passage(one, other).is_some() {
            continue;
        }
        let passage = passage(catalog, &by, entry)?;
        draft
            .set_passage(one, other, Some(passage))
            .map_err(|source| ContentError::Entity { name: by, source })?;
        changed += 1;
    }
    for entry in &file.end {
        let at = gate(&draft, &entry.place, &entry.place)?;
        if draft.end(at).is_some() {
            continue;
        }
        let owner = entry.owner.as_deref();
        let owner = owner.map(|name| gate(&draft, &entry.place, name));
        let first = entry.first.as_deref();
        let end = End {
            owner: owner.transpose()?.map(|owner| owner.place),
            first: first
                .map(|name| tag(catalog, &entry.place, name))
                .transpose()?,
        };
        draft
            .set_end(at, Some(end))
            .map_err(|source| ContentError::Entity {
                name: entry.place.clone(),
                source,
            })?;
        changed += 1;
    }
    for entry in &file.means {
        let number = |name: &Option<String>| {
            let found = |name| property(catalog, &entry.name, name);
            name.as_deref().map(found).transpose()
        };
        let through = entry.through.as_deref();
        let means = Means {
            range: number(&entry.range)?,
            load: number(&entry.load)?,
            seconds: entry.seconds,
            through: through
                .map(|name| tag(catalog, &entry.name, name))
                .transpose()?,
        };
        if draft.means(&entry.name) != Some(&means) {
            draft.set_means(&entry.name, Some(means));
            changed += 1;
        }
    }
    *world = draft;
    Ok(changed)
}

// What holds a room, which is named after it.
fn holder_of(name: &str) -> Option<&str> {
    name.rsplit_once(" / ").map(|(holder, _)| holder)
}

// The system of an entity of the files, or of a room of one.
fn region_of(homes: &BTreeMap<&str, RegionId>, name: &str) -> RegionId {
    let found = homes.get(name);
    let found = found.or_else(|| homes.get(holder_of(name)?));
    found.copied().unwrap_or_default()
}

// What names one thing is written once.
fn once(file: &File) -> Result<(), ContentError> {
    let mut seen = BTreeSet::new();
    let means = file.means.iter().map(|means| ("means", means.name.clone()));
    let ends = file.end.iter().map(|end| ("end", end.place.clone()));
    let passages = file.passage.iter().map(|passage| {
        let mut between = passage.between.clone();
        between.sort();
        ("passage", between.join(" - "))
    });
    for (table, name) in means.chain(ends).chain(passages) {
        if !seen.insert((table, name.clone())) {
            let twice = format!("the {table} `{name}` is written twice");
            return Err(ContentError::Galaxy(twice));
        }
    }
    Ok(())
}

// The region of each system: the first is the usual one, the others follow as written.
fn systems(file: &File) -> Result<BTreeMap<&str, RegionId>, ContentError> {
    let mut systems = BTreeMap::new();
    for (rank, entry) in file.system.iter().enumerate() {
        let region = u32::try_from(rank)
            .ok()
            .and_then(|rank| RegionId::new(rank).ok());
        let region = region.ok_or_else(|| ContentError::TooLarge(entry.name.clone()))?;
        if systems.insert(entry.name.as_str(), region).is_some() {
            let twice = format!("the system `{}` is written twice", entry.name);
            return Err(ContentError::Galaxy(twice));
        }
    }
    Ok(systems)
}

// The system of each entity: its own word, else that of what holds it or of what it turns around.
fn homes<'a>(
    file: &'a File,
    systems: &BTreeMap<&str, RegionId>,
) -> Result<BTreeMap<&'a str, RegionId>, ContentError> {
    let mut entries: BTreeMap<&str, &EntityEntry> = BTreeMap::new();
    for entry in &file.entity {
        if entries.insert(&entry.name, entry).is_some() {
            return Err(ContentError::TwiceEntity(entry.name.clone()));
        }
    }
    let mut homes = BTreeMap::new();
    for entry in &file.entity {
        let mut next = Some(entry);
        // No chain is longer than the list: a loop ends there, and is refused when placed.
        for _ in 0..=file.entity.len() {
            let Some(current) = next else { break };
            if let Some(name) = &current.system {
                let region = systems.get(name.as_str());
                let region = region.ok_or_else(|| unknown(&current.name, "system", name))?;
                homes.insert(entry.name.as_str(), *region);
                break;
            }
            let around = current.orbit.as_ref().map(|orbit| &orbit.around);
            let holder = current.location.as_ref().or(around);
            // A room is named after what holds it.
            next = holder.and_then(|name| {
                let owner = || entries.get(holder_of(name)?);
                entries.get(name.as_str()).or_else(owner).copied()
            });
        }
    }
    Ok(homes)
}

// How many at a time a passage or a way lets in, and what it risks.
pub(crate) fn crossing(
    catalog: &Catalog,
    by: &str,
    (at_once, interval, chance, effect): (Option<u32>, Option<u64>, u8, &Option<String>),
) -> Result<(Option<Flow>, Option<Hazard>), ContentError> {
    let wrong = |what: &str| ContentError::Galaxy(format!("`{by}`: {what}"));
    let flow = match (at_once, interval) {
        (Some(at_once), Some(every)) => Some(Flow { at_once, every }),
        (None, None) => None,
        _ => return Err(wrong("`at_once` goes with `interval`")),
    };
    let hazard = match effect {
        Some(name) if (1..=100).contains(&chance) => {
            let found = catalog.effects().find(|row| &row.name == name);
            let effect_id = found.ok_or_else(|| unknown(by, "effect", name))?.id;
            Some(Hazard { chance, effect_id })
        }
        None if chance == 0 => None,
        _ => return Err(wrong("a `chance` from 1 to 100 goes with an `effect`")),
    };
    Ok((flow, hazard))
}

fn passage(catalog: &Catalog, by: &str, entry: &PassageEntry) -> Result<Passage, ContentError> {
    let too_large = || ContentError::TooLarge(by.to_owned());
    let wrong = |what: &str| ContentError::Galaxy(format!("`{by}`: {what}"));
    let days = |days: u64| days.checked_mul(SECONDS_PER_DAY).ok_or_else(too_large);
    let value = |points| Value::from_points(points).ok_or_else(too_large);
    let scheduled = entry.starts.is_some() || entry.lasts.is_some() || entry.every.is_some();
    let open = scheduled
        .then(|| {
            Ok::<_, ContentError>(Schedule {
                starts: GameTime::from_seconds(days(entry.starts.unwrap_or(0))?),
                lasts: entry.lasts.map(days).transpose()?,
                every: entry.every.map(days).transpose()?,
            })
        })
        .transpose()?;
    let written = (entry.at_once, entry.interval, entry.chance, &entry.effect);
    let (flow, hazard) = crossing(catalog, by, written)?;
    if let (Some(least), Some(most)) = (entry.smallest, entry.largest)
        && least > most
    {
        return Err(wrong("`smallest` is past `largest`"));
    }
    let accepts = entry.accepts.iter().map(|one| {
        let least = one.at_least.unwrap_or(0);
        if least < 0 {
            return Err(wrong("an `at_least` is zero or more"));
        }
        let at_least = value(least)?;
        match (&one.property, &one.tag) {
            (Some(name), None) => Ok(Accepted::Number {
                property: property(catalog, by, name)?,
                at_least,
            }),
            (None, Some(name)) if one.at_least.is_none() => {
                let found = catalog.tags().find(|tag| &tag.name == name);
                Ok(Accepted::Tag(
                    found.ok_or_else(|| unknown(by, "tag", name))?.id,
                ))
            }
            _ => Err(wrong(
                "`accepts` takes a `property` with its `at_least`, or a `tag`",
            )),
        }
    });
    let collapses = entry
        .collapses
        .map(|kilometres| kilometres.checked_mul(1_000));
    Ok(Passage {
        seconds: entry.seconds,
        access: access(catalog, by, entry.access, entry.pass_tag.as_deref())?,
        open,
        hazard,
        flow,
        sizes: Sizes {
            smallest: entry.smallest.map(value).transpose()?,
            largest: entry.largest.map(value).transpose()?,
        },
        accepts: accepts.collect::<Result<_, _>>()?,
        collapses: collapses
            .map(|metres| metres.ok_or_else(too_large))
            .transpose()?,
    })
}

fn property(
    catalog: &Catalog,
    by: &str,
    name: &str,
) -> Result<Id<sim::catalog::records::Property>, ContentError> {
    let found = catalog.properties().find(|row| row.name == name);
    Ok(found.ok_or_else(|| unknown(by, "property", name))?.id)
}

fn tag(
    catalog: &Catalog,
    by: &str,
    name: &str,
) -> Result<Id<sim::catalog::records::Tag>, ContentError> {
    let found = catalog.tags().find(|tag| tag.name == name);
    Ok(found.ok_or_else(|| unknown(by, "tag", name))?.id)
}

fn unknown(by: &str, table: &'static str, name: &str) -> ContentError {
    ContentError::Unknown {
        by: by.to_owned(),
        table,
        name: name.to_owned(),
    }
}
