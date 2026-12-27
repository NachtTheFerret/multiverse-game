//! Which sources act on whom: their own, and those of the place they live in. A source can
//! start or stop at any date; what it changes counts from the next decision.

use std::collections::BTreeSet;

use thiserror::Error;

use super::profile::{self, SourceId};
use super::{People, PersonId};
use crate::matter::PlaceId;
use crate::time::GameTime;

/// Why a change of source was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SourceError {
    /// No inhabitant has that rank.
    #[error("there is no such inhabitant")]
    UnknownPerson,
    /// No place has that rank.
    #[error("there is no such place")]
    UnknownPlace,
    /// No source has that rank.
    #[error("there is no such source")]
    UnknownSource,
}

impl People {
    pub(crate) fn set_source(
        &mut self,
        id: PersonId,
        source: SourceId,
        acts: bool,
        now: GameTime,
    ) -> Result<(), SourceError> {
        self.check_source(source)?;
        let person = self
            .persons
            .get_mut(id.index())
            .filter(|person| person.left().is_none())
            .ok_or(SourceError::UnknownPerson)?;
        if acts {
            person.sources.insert(source);
        } else {
            person.sources.remove(&source);
        }
        self.reprofile(id, now);
        Ok(())
    }

    // The place has been checked by the world, which knows how many there are.
    pub(crate) fn set_place_source(
        &mut self,
        place: PlaceId,
        source: SourceId,
        acts: bool,
        now: GameTime,
    ) -> Result<(), SourceError> {
        self.check_source(source)?;
        if acts {
            self.of_places.insert((place, source));
        } else {
            self.of_places.remove(&(place, source));
        }
        let here: Vec<PersonId> = self
            .ids()
            .filter(|&id| self.place_of(id) == place)
            .collect();
        for id in here {
            self.reprofile(id, now);
        }
        Ok(())
    }

    fn check_source(&self, source: SourceId) -> Result<(), SourceError> {
        if source.index() < self.sources.len() {
            Ok(())
        } else {
            Err(SourceError::UnknownSource)
        }
    }

    // Recomputed only when a source changes, never at each decision.
    pub(super) fn reprofile(&mut self, id: PersonId, now: GameTime) {
        let place = self.place_of(id);
        let mut acting: BTreeSet<SourceId> = self.persons[id.index()].sources.clone();
        let here = (place, SourceId::new(0))..=(place, SourceId::new(usize::MAX));
        acting.extend(self.of_places.range(here).map(|&(_, source)| source));
        let after = profile::combine(&self.kinds, &self.sources, &acting);
        let person = &mut self.persons[id.index()];
        person.needs.follow(&person.profile, &after, now);
        person.profile = after;
    }
}
