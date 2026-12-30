//! The way back of a traveller whose gate has gone: another gate of the system it came from,
//! and without one that system through the void. No one is held between two for ever.

use super::eject::drifting;
use super::passage::{LONGEST, carries};
use super::{Gate, World};
use crate::catalog::Catalog;
use crate::id::{Id, RegionId};
use crate::region::entity::Entity;
use crate::region::path::distance;
use crate::region::{EntityError, Position};
use crate::time::GameTime;

impl World {
    // Sends a traveller waiting between two systems to somewhere else of the one it left.
    pub(super) fn go_elsewhere(
        &mut self,
        catalog: &Catalog,
        traveller: Id<Entity>,
    ) -> Result<GameTime, EntityError> {
        let now = self.now;
        let voyage = self.voyages.get(&traveller);
        let voyage = voyage.ok_or(EntityError::UnknownEntity(traveller))?;
        let (home, at) = (voyage.from.region, voyage.to);
        // Nor one whose passage from where it waits would refuse it on arrival.
        let tags = voyage.load.tags(catalog, traveller)?;
        let by_passage = voyage.means.is_none();
        let reached = |gate: &Gate| {
            let passage = self.passage(at, *gate).filter(|_| by_passage);
            let access = passage.and_then(|passage| passage.access);
            access.is_none_or(|access| carries(&tags, &access))
        };
        let gates = self.passages.keys().flat_map(|&(one, other)| [one, other]);
        let gates = gates.filter(|gate| gate.region == home && reached(gate));
        let gate = self.first_open(catalog, traveller, home, gates.map(|gate| gate.place))?;
        // Without a gate it lands at any place of the system, one that nothing holds.
        let place = match gate {
            Some(_) => None,
            None => {
                let kind = catalog.rules().and_then(|rules| rules.place_tag_id);
                let region = self.regions.get(&home);
                let held = region.into_iter().flat_map(|region| {
                    region
                        .entities()
                        .filter(|entity| entity.located_in_id.is_none())
                        .filter(|entity| region.trip(entity.id).is_none())
                        // A place, and not someone or something left lying there.
                        .filter(|entity| {
                            kind.is_none_or(|kind| {
                                let tags = region.tags(catalog, entity.id);
                                tags.is_ok_and(|tags| tags.iter().any(|found| found.tag == kind))
                            })
                        })
                        .map(|entity| entity.id)
                });
                self.first_open(catalog, traveller, home, held)?
            }
        };
        let to = gate.or(place).ok_or(EntityError::NoWay(at.place))?;
        let to = Gate {
            region: home,
            place: to,
        };
        let stars = (self.stars.get(&at.region).copied()).zip(self.stars.get(&home).copied());
        let through_the_void = gate.is_none() || voyage.adrift.is_some();
        let passage = self.passage(at, to).filter(|_| voyage.means.is_none());
        let mut lasting = passage.map_or_else(
            || voyage.arrives.seconds() - voyage.departs.seconds(),
            |passage| passage.seconds,
        );
        let mut adrift: Option<Position> = None;
        if let Some((here, there)) = stars.filter(|_| through_the_void) {
            lasting = drifting(&voyage.load, catalog, traveller, distance(here, there));
            adrift = Some(here);
        }
        // Better waiting at the door, which may open, than drifting with no way to move.
        if gate.is_none() && (adrift.is_none() || lasting == LONGEST) {
            return Err(EntityError::CannotTravel(traveller));
        }
        let arrives = now.after(lasting.min(LONGEST));
        let voyage = self.voyages.get_mut(&traveller);
        let voyage = voyage.ok_or(EntityError::UnknownEntity(traveller))?;
        (voyage.from, voyage.to) = (at, to);
        (voyage.departs, voyage.arrives) = (now, arrives);
        (voyage.collapses, voyage.shut) = (None, None);
        voyage.adrift = adrift;
        voyage.back = false;
        Ok(arrives)
    }

    // The first of those places of a system, by identifier, that lets the traveller in.
    fn first_open(
        &self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        region: RegionId,
        places: impl Iterator<Item = Id<Entity>>,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let mut places: Vec<_> = places.collect();
        places.sort_unstable();
        places.dedup();
        let voyage = self.voyages.get(&traveller);
        let voyage = voyage.ok_or(EntityError::UnknownEntity(traveller))?;
        let tags = voyage.load.tags(catalog, traveller)?;
        let Some(there) = self.regions.get(&region) else {
            return Ok(None);
        };
        for place in places {
            if self.check_gate(Gate { region, place }).is_err() {
                continue;
            }
            if there
                .shut_to(place, |access| carries(&tags, access))?
                .is_none()
            {
                return Ok(Some(place));
            }
        }
        Ok(None)
    }
}
