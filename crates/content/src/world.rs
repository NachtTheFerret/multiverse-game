//! Puts the entities of the content into a region.

use std::collections::{BTreeMap, BTreeSet};

use sim::catalog::Catalog;
use sim::id::Id;
use sim::region::entity::Entity;
use sim::region::{Access, EntityError, Orbit, Region, Way, Zone};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::value::Value;

use crate::ContentError;
use crate::files::{AccessEntry, EntityEntry, File, OrbitEntry, WayEntry, ZoneEntry};
use crate::galaxy::crossing;

/// Adds to the region the entities it does not hold yet, by name, and returns how many.
/// Those it holds are left as they are. On a refusal the region does not change.
pub fn populate(
    file: &File,
    catalog: &Catalog,
    region: &mut Region,
    now: GameTime,
) -> Result<usize, ContentError> {
    let rows = Rows {
        entity: file.entity.iter().collect(),
        way: file.way.iter().collect(),
        zone: file.zone.iter().collect(),
    };
    place(&rows, catalog, region, now)
}

// What one region starts with.
pub(crate) struct Rows<'a> {
    pub(crate) entity: Vec<&'a EntityEntry>,
    pub(crate) way: Vec<&'a WayEntry>,
    pub(crate) zone: Vec<&'a ZoneEntry>,
}

pub(crate) fn place(
    file: &Rows,
    catalog: &Catalog,
    region: &mut Region,
    now: GameTime,
) -> Result<usize, ContentError> {
    let mut draft = region.clone();
    let mut ids: BTreeMap<String, Id<Entity>> = draft
        .all_entities()
        .filter_map(|entity| Some((entity.name.clone()?, entity.id)))
        .collect();
    let mut written = BTreeSet::new();
    let mut new = Vec::new();
    // Every entity exists before any is placed: a home may be written after its inhabitant.
    for &entry in &file.entity {
        if !written.insert(entry.name.as_str()) {
            return Err(ContentError::TwiceEntity(entry.name.clone()));
        }
        // That mark is how a room is named.
        if entry.name.contains(" / ") {
            return Err(ContentError::RoomName(entry.name.clone()));
        }
        if ids.contains_key(&entry.name) {
            continue;
        }
        let profile = catalog.profiles().find(|p| p.name == entry.profile);
        let profile = profile.ok_or_else(|| unknown(entry, "profile", &entry.profile))?;
        let created = draft.create(catalog, Some(entry.name.clone()), profile.id, now);
        let id = created.map_err(|source| refused(entry, source))?;
        ids.insert(entry.name.clone(), id);
        // Its places are named after it, so that the files can put someone in one.
        for (room, inside) in draft.born_inside(id) {
            ids.insert(room, inside);
        }
        new.push((entry, id));
    }
    let find = |entry: &EntityEntry, name: &Option<String>| {
        name.as_ref()
            .map(|name| {
                ids.get(name)
                    .copied()
                    .ok_or_else(|| unknown(entry, "entity", name))
            })
            .transpose()
    };
    for &(entry, id) in &new {
        let home = find(entry, &entry.home)?;
        let place = find(entry, &entry.location)?;
        draft
            .set_home(id, home)
            .map_err(|source| refused(entry, source))?;
        draft
            .enter(catalog, id, place)
            .map_err(|source| refused(entry, source))?;
        for added in &entry.profiles {
            let row = catalog.profiles().find(|row| row.name == added.name);
            let row = row.ok_or_else(|| unknown(entry, "profile", &added.name))?;
            draft
                .add_profile_at(catalog, id, row.id, added.degree, now)
                .map_err(|source| refused(entry, source))?;
        }
        for effect in &entry.effects {
            let row = catalog.effects().find(|row| &row.name == effect);
            let row = row.ok_or_else(|| unknown(entry, "effect", effect))?;
            draft
                .add_effect(catalog, id, row.id, now)
                .map_err(|source| refused(entry, source))?;
        }
        for (property, &points) in &entry.values {
            let row = catalog.properties().find(|p| &p.name == property);
            let row = row.ok_or_else(|| unknown(entry, "property", property))?;
            let value = Value::from_points(points)
                .ok_or_else(|| ContentError::TooLarge(entry.name.clone()))?;
            draft
                .set_own_base(catalog, id, row.id, value)
                .map_err(|source| refused(entry, source))?;
        }
    }
    // Orbits come once everything is placed: what something turns around may itself turn.
    for &(entry, id) in &new {
        let Some(written) = &entry.orbit else {
            continue;
        };
        let centre = ids.get(&written.around).copied();
        let centre = centre.ok_or_else(|| unknown(entry, "entity", &written.around))?;
        let orbit = orbit(entry, written, centre)?;
        draft
            .set_orbit(id, Some(orbit))
            .map_err(|source| refused(entry, source))?;
    }
    group(&mut draft, catalog, &new, &ids)?;
    for &(entry, id) in &new {
        let shut = access(
            catalog,
            &entry.name,
            entry.access,
            entry.pass_tag.as_deref(),
        )?;
        if shut.is_some() {
            draft
                .set_access(id, shut)
                .map_err(|source| refused(entry, source))?;
        }
    }
    ways(file, catalog, &mut draft, &ids)?;
    zones(file, catalog, &mut draft, &ids)?;
    // Trips come last: how fast one goes may depend on all the rest.
    for &(entry, id) in &new {
        let Some(to) = find(entry, &entry.going)? else {
            continue;
        };
        let sent = if entry.cross {
            draft.set_out_across(catalog, id, to, now)
        } else {
            draft.set_out(catalog, id, to, now)
        };
        match sent {
            // Turned away at departure, it stays where it is.
            Ok(_) => {}
            Err(EntityError::Shut(_) | EntityError::NoWay(_) | EntityError::WrongSize(_)) => {}
            Err(source) => return Err(refused(entry, source)),
        }
    }
    let added = new.len();
    if added > 0 {
        *region = draft;
    }
    Ok(added)
}

// Opens the ways not yet there.
fn ways(
    file: &Rows,
    catalog: &Catalog,
    draft: &mut Region,
    ids: &BTreeMap<String, Id<Entity>>,
) -> Result<(), ContentError> {
    for entry in &file.way {
        let by = entry.between.join(" - ");
        let end = |name: &String| {
            let unknown = || ContentError::Unknown {
                by: by.clone(),
                table: "entity",
                name: name.clone(),
            };
            ids.get(name).copied().ok_or_else(unknown)
        };
        let [one, other] = &entry.between;
        let (one, other) = (end(one)?, end(other)?);
        if draft.way(one, other).is_some() {
            continue;
        }
        let written = (entry.at_once, entry.interval, entry.chance, &entry.effect);
        let (flow, hazard) = crossing(catalog, &by, written)?;
        let way = Way {
            flow,
            hazard,
            metres: entry.metres,
            seconds: entry.seconds,
            access: access(catalog, &by, entry.access, entry.pass_tag.as_deref())?,
            ..Way::default()
        };
        draft
            .set_way(one, other, Some(way))
            .map_err(|source| ContentError::Entity {
                name: by.clone(),
                source,
            })?;
    }
    Ok(())
}

// Lays the zones around what has none yet.
fn zones(
    file: &Rows,
    catalog: &Catalog,
    draft: &mut Region,
    ids: &BTreeMap<String, Id<Entity>>,
) -> Result<(), ContentError> {
    let mut laid: BTreeMap<Id<Entity>, Vec<Zone>> = BTreeMap::new();
    for entry in &file.zone {
        let unknown = |table, name: &str| ContentError::Unknown {
            by: entry.around.clone(),
            table,
            name: name.to_owned(),
        };
        let centre = ids.get(&entry.around).copied();
        let centre = centre.ok_or_else(|| unknown("entity", &entry.around))?;
        let eased_by = entry.eased_by.as_ref().map(|name| {
            let found = catalog.properties().find(|row| &row.name == name);
            found
                .map(|row| row.id)
                .ok_or_else(|| unknown("property", name))
        });
        let effect = entry.effect.as_ref().map(|name| {
            let found = catalog.effects().find(|row| &row.name == name);
            found
                .map(|row| row.id)
                .ok_or_else(|| unknown("effect", name))
        });
        let crush = entry.crush.as_ref().map(|name| {
            let found = catalog.effects().find(|row| &row.name == name);
            found
                .map(|row| row.id)
                .ok_or_else(|| unknown("effect", name))
        });
        let too_large = || ContentError::TooLarge(entry.around.clone());
        let metres = |kilometres: u64| kilometres.checked_mul(1_000).ok_or_else(too_large);
        let seconds = |days: u64| days.checked_mul(SECONDS_PER_DAY).ok_or_else(too_large);
        let harms = entry.danger > 0;
        let wrong = entry.pace > 100 || entry.danger > 100 || entry.inner > entry.outer;
        // A danger goes with what it does, and only with it.
        // Only the rocks of a field that does harm crush.
        let crushes = entry.crush.is_none() || (harms && entry.rock > 0);
        // Only what does harm wears.
        let wears = entry.damage == 0 || harms;
        if wrong || !crushes || !wears || harms != entry.effect.is_some() {
            return Err(ContentError::Zone(entry.around.clone()));
        }
        laid.entry(centre).or_default().push(Zone {
            inner: metres(entry.inner)?,
            outer: metres(entry.outer)?,
            pace: entry.pace,
            danger: entry.danger,
            effect_id: effect.transpose()?,
            eased_by: eased_by.transpose()?,
            rock: entry.rock,
            damage: entry.damage,
            crush_id: crush.transpose()?,
            starts: GameTime::from_seconds(seconds(entry.starts)?),
            lasts: entry.lasts.map(seconds).transpose()?,
            every: entry.every.map(seconds).transpose()?,
        });
    }
    for (centre, zones) in laid {
        if draft.zones(centre).is_empty() {
            draft
                .set_zones(centre, zones)
                .map_err(|source| ContentError::Entity {
                    name: "zone".to_owned(),
                    source,
                })?;
        }
    }
    Ok(())
}

// A tag is written where the access is reserved, and nowhere else.
pub(crate) fn access(
    catalog: &Catalog,
    by: &str,
    written: Option<AccessEntry>,
    pass_tag: Option<&str>,
) -> Result<Option<Access>, ContentError> {
    let wrong = || ContentError::Access(by.to_owned());
    match (written, pass_tag) {
        (None | Some(AccessEntry::Open), None) => Ok(None),
        (Some(AccessEntry::Closed), None) => Ok(Some(Access::Closed)),
        (Some(AccessEntry::Reserved), Some(name)) => {
            let tag = catalog.tags().find(|tag| tag.name == name);
            let tag = tag.ok_or_else(|| ContentError::Unknown {
                by: by.to_owned(),
                table: "tag",
                name: name.to_owned(),
            })?;
            Ok(Some(Access::Reserved(tag.id)))
        }
        _ => Err(wrong()),
    }
}

// From kilometres, days and degrees to metres, seconds and 65 536ths of a turn.
fn orbit(
    entry: &EntityEntry,
    written: &OrbitEntry,
    centre_id: Id<Entity>,
) -> Result<Orbit, ContentError> {
    let too_large = || ContentError::TooLarge(entry.name.clone());
    let radius = written.distance.checked_mul(1_000).ok_or_else(too_large)?;
    let period = written.days.checked_mul(SECONDS_PER_DAY);
    let phase = u32::from(written.angle % 360) * 65_536 / 360;
    Ok(Orbit {
        centre_id,
        radius,
        period: period.ok_or_else(too_large)?,
        phase: u16::try_from(phase).expect("less than a turn"),
    })
}

// Makes the groups among the new entities. Every group exists before any is put in another,
// and members are spread last, around the rest that homes and own values give.
fn group(
    draft: &mut Region,
    catalog: &Catalog,
    new: &[(&EntityEntry, Id<Entity>)],
    ids: &BTreeMap<String, Id<Entity>>,
) -> Result<(), ContentError> {
    for &(entry, id) in new {
        match entry.headcount {
            Some(headcount) => draft
                .make_group(id, headcount)
                .map_err(|source| refused(entry, source))?,
            None if entry.parent.is_some() || !entry.spread.is_empty() => {
                return Err(ContentError::NotAGroup(entry.name.clone()));
            }
            None => {}
        }
    }
    for &(entry, id) in new {
        if let Some(name) = &entry.parent {
            let parent = ids.get(name).copied();
            let parent = parent.ok_or_else(|| unknown(entry, "entity", name))?;
            draft
                .set_parent_group(id, Some(parent))
                .map_err(|source| refused(entry, source))?;
        }
        for (property, written) in &entry.spread {
            let row = catalog.properties().find(|p| &p.name == property);
            let row = row.ok_or_else(|| unknown(entry, "property", property))?;
            let mut segments = BTreeMap::new();
            for (segment, &count) in written {
                let refused = || ContentError::Segment {
                    name: entry.name.clone(),
                    segment: segment.clone(),
                };
                let parsed: i8 = segment.parse().map_err(|_| refused())?;
                // `1` and `+1` are one segment: the second would take the place of the first.
                if segments.insert(parsed, count).is_some() {
                    return Err(refused());
                }
            }
            draft
                .spread(catalog, id, row.id, &segments)
                .map_err(|source| refused(entry, source))?;
        }
    }
    Ok(())
}

fn unknown(entry: &EntityEntry, table: &'static str, name: &str) -> ContentError {
    ContentError::Unknown {
        by: entry.name.clone(),
        table,
        name: name.to_owned(),
    }
}

fn refused(entry: &EntityEntry, source: EntityError) -> ContentError {
    ContentError::Entity {
        name: entry.name.clone(),
        source,
    }
}

#[cfg(test)]
mod tests;
