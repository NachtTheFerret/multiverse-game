//! The places inside an entity, as a ship holds a cockpit and a hold. A ship is not a place:
//! one is in one of its rooms.

use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{EntityError, Region};
use crate::time::GameTime;
use crate::value::Value;

impl Region {
    // Gives birth to the rooms its profile writes, in their order. A room holds none: the
    // catalogue refuses it.
    pub(in crate::region) fn furnish(
        &mut self,
        catalog: &Catalog,
        holder: Id<Entity>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let birth = self.entity(holder)?.birth_profile_id;
        let name = self.entity(holder)?.name.clone();
        let written = catalog.lineage(birth).find(|row| !row.rooms.is_empty());
        for room in written.map_or(&[][..], |row| &row.rooms) {
            let named = name.as_ref().map(|name| format!("{name} / {}", room.name));
            let inside = self.create(catalog, named, room.profile_id, now)?;
            self.entity_mut(inside)?.located_in_id = Some(holder);
        }
        Ok(())
    }

    /// The named entities inside a holder, with their names.
    pub fn born_inside(&self, holder: Id<Entity>) -> Vec<(String, Id<Entity>)> {
        let inside = self.entities.values();
        let inside = inside.filter(|entity| entity.located_in_id == Some(holder));
        inside
            .filter_map(|entity| Some((entity.name.clone()?, entity.id)))
            .collect()
    }

    /// Puts an entity where it is told to be: in `place` if that is a place, else in its first
    /// room. What is itself a place, a room or a planet, can be held by anything.
    pub fn enter(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        place: Option<Id<Entity>>,
    ) -> Result<(), EntityError> {
        let place = place.map(|place| self.room(catalog, id, place));
        self.set_location(id, place.transpose()?)
    }

    // Whether what sets out is not larger than what its destination takes.
    pub(in crate::region) fn fits(
        &self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        place: Id<Entity>,
    ) -> Result<bool, EntityError> {
        let Some(docking) = catalog.rules().and_then(|rules| rules.docking) else {
            return Ok(true);
        };
        let read = |of, property| match self.resolve(catalog, of, property) {
            Ok(found) => Ok(Some(found.value)),
            Err(EntityError::NotItsProperty(_)) => Ok(None),
            Err(error) => Err(error),
        };
        let size = read(traveller, docking.size_property_id)?;
        let largest = read(place, docking.largest_property_id)?;
        // Zero is what a place that says nothing reads.
        let limit = largest.filter(|&largest| largest != Value::ZERO);
        Ok(size.zip(limit).is_none_or(|(size, most)| size <= most))
    }

    pub(in crate::region) fn room(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        place: Id<Entity>,
    ) -> Result<Id<Entity>, EntityError> {
        let Some(tag) = catalog.rules().and_then(|rules| rules.place_tag_id) else {
            return Ok(place);
        };
        let is_place = |of| {
            let tags = self.tags(catalog, of)?;
            Ok::<_, EntityError>(tags.iter().any(|found| found.tag == tag))
        };
        if is_place(place)? || is_place(id)? {
            return Ok(place);
        }
        // The rooms are born right after their holder, in the order of the model: what was
        // there before it and has been put inside since comes after them.
        let after = self.entities.range(place..);
        let before = self.entities.range(..place);
        for (_, inside) in after.chain(before) {
            if inside.located_in_id == Some(place)
                && inside.ended_at.is_none()
                && is_place(inside.id)?
            {
                return Ok(inside.id);
            }
        }
        Err(EntityError::NotAPlace(place))
    }
}
