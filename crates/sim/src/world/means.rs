//! The means of crossing between two systems that need no passage: through the void, a
//! teleportation, or whatever content adds. The engine knows none of them by name.

use serde::{Deserialize, Serialize};

use super::{Gate, World};
use crate::catalog::Catalog;
use crate::catalog::records::{Property, Tag};
use crate::id::{Id, RegionId};
use crate::region::entity::Entity;
use crate::region::path::distance;
use crate::region::{EntityError, Position, Region};
use crate::time::GameTime;

/// The metres of a light-year, the unit of a range.
pub const LIGHT_YEAR: u64 = 9_460_730_472_580_800;

/// A way of crossing with no passage, as content sets it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Means {
    /// The number of the traveller that says how far it reaches, in light-years: without that
    /// number, it cannot. No limit without it.
    pub range: Option<Id<Property>>,
    /// The number of the traveller that says how much it can take: all that is inside it counts
    /// one, rooms and things included. No limit without it.
    pub load: Option<Id<Property>>,
    /// How long it takes, in seconds, whatever the distance. Without it, the distance at the
    /// speed of the traveller.
    pub seconds: Option<u64>,
    /// The tag that lets its bearer pass closed places by this means.
    pub through: Option<Id<Tag>>,
}

impl World {
    /// Says where a system is, in metres in the plane of the galaxy.
    pub fn set_star(&mut self, region: RegionId, at: Position) {
        self.stars.insert(region, at);
    }

    /// Where a system is, if it was said.
    pub fn star(&self, region: RegionId) -> Option<Position> {
        self.stars.get(&region).copied()
    }

    /// A means of crossing, by its name.
    pub fn means(&self, name: &str) -> Option<&Means> {
        self.means.get(name)
    }

    /// Adds a means of crossing, changes it, or takes it away.
    pub fn set_means(&mut self, name: &str, means: Option<Means>) {
        match means {
            Some(means) => self.means.insert(name.to_owned(), means),
            None => self.means.remove(name),
        };
    }

    /// Sends a traveller to a place of another system by a means that needs no passage, from
    /// wherever it is. Returns when it arrives.
    pub fn cross(
        &mut self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        name: &str,
        to: Gate,
    ) -> Result<GameTime, EntityError> {
        self.serve(catalog, self.now)?;
        let (place, lasting) = self.quote_means(catalog, region, traveller, name, to)?;
        self.leave_queue(traveller);
        let from = Gate { region, place };
        let means = (Some(name.to_owned()), None);
        let when = (self.now, lasting);
        self.depart(catalog, (from, to), traveller, when, means)
    }

    // Where the traveller would leave from by a means, and how long it would take.
    pub(super) fn quote_means(
        &self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        name: &str,
        to: Gate,
    ) -> Result<(Id<Entity>, u64), EntityError> {
        let no_way = EntityError::NoWay(to.place);
        let Some(&means) = self.means.get(name) else {
            return Err(no_way);
        };
        if region == to.region {
            return Err(no_way);
        }
        let (here, place) = self.ready(region, traveller)?;
        self.check_gate(to)?;
        let (from, toward) = self
            .stars
            .get(&region)
            .zip(self.stars.get(&to.region))
            .ok_or(EntityError::NoWay(to.place))?;
        let metres = distance(*from, *toward);

        if let Some(range) = means.range {
            let reach = number(here, catalog, traveller, range)?;
            let reach = u128::from(reach) * u128::from(LIGHT_YEAR) / 1_000;
            if reach < u128::from(metres) {
                return Err(EntityError::TooFar(traveller));
            }
        }
        if let Some(load) = means.load {
            let most = number(here, catalog, traveller, load).map_or(0, |most| most / 1_000);
            if here.carried(traveller) > most {
                return Err(EntityError::TooMany(traveller));
            }
        }
        if !passes_through(here, catalog, traveller, means.through)?
            && let Some(shut) = here.closed_around(place)?
        {
            return Err(EntityError::Shut(shut));
        }
        let lasting = match means.seconds {
            Some(seconds) => seconds,
            None => here.quickest(catalog, traveller, metres)?,
        };
        Ok((place, lasting))
    }
}

// A number of the traveller, in thousandths; who has none cannot use what asks for it.
fn number(
    region: &Region,
    catalog: &Catalog,
    traveller: Id<Entity>,
    property: Id<Property>,
) -> Result<u64, EntityError> {
    match region.resolve(catalog, traveller, property) {
        Ok(read) => Ok(u64::try_from(read.value.thousandths()).unwrap_or(0)),
        Err(EntityError::NotItsProperty(_)) => Err(EntityError::CannotTravel(traveller)),
        Err(error) => Err(error),
    }
}

pub(super) fn passes_through(
    region: &Region,
    catalog: &Catalog,
    traveller: Id<Entity>,
    through: Option<Id<Tag>>,
) -> Result<bool, EntityError> {
    let tags = region.tags(catalog, traveller)?;
    Ok(through.is_some_and(|tag| tags.iter().any(|found| found.tag == tag)))
}
