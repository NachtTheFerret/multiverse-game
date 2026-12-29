//! Puts the entities of the content into a region.

use std::collections::{BTreeMap, BTreeSet};

use sim::catalog::Catalog;
use sim::id::Id;
use sim::region::entity::Entity;
use sim::region::{EntityError, Region};
use sim::time::GameTime;
use sim::value::Value;

use crate::ContentError;
use crate::files::{EntityEntry, File};

/// Adds to the region the entities it does not hold yet, by name, and returns how many.
/// Those it holds are left as they are. On a refusal the region does not change.
pub fn populate(
    file: &File,
    catalog: &Catalog,
    region: &mut Region,
    now: GameTime,
) -> Result<usize, ContentError> {
    let mut draft = region.clone();
    let mut ids: BTreeMap<String, Id<Entity>> = draft
        .entities()
        .filter_map(|entity| Some((entity.name.clone()?, entity.id)))
        .collect();
    let mut written = BTreeSet::new();
    let mut new = Vec::new();
    // Every entity exists before any is placed: a home may be written after its inhabitant.
    for entry in &file.entity {
        if !written.insert(entry.name.as_str()) {
            return Err(ContentError::TwiceEntity(entry.name.clone()));
        }
        if ids.contains_key(&entry.name) {
            continue;
        }
        let profile = catalog.profiles().find(|p| p.name == entry.profile);
        let profile = profile.ok_or_else(|| unknown(entry, "profile", &entry.profile))?;
        let created = draft.create(catalog, Some(entry.name.clone()), profile.id, now);
        let id = created.map_err(|source| refused(entry, source))?;
        ids.insert(entry.name.clone(), id);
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
            .set_location(id, place)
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
    let added = new.len();
    if added > 0 {
        *region = draft;
    }
    Ok(added)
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
