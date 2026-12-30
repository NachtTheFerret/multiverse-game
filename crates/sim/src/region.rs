//! A region: one star system, with its entities and what differs from their profiles.
//! A region never reads or changes another one.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::Catalog;
use crate::catalog::records::{Effect, Link, Profile, Property, Tag, Visibility};
use crate::id::{Id, RegionId};
use crate::line::Line;
use crate::time::GameTime;
use crate::value::Value;
use crate::world::Transit;

mod access;
mod aim;
mod beat;
mod crowd;
pub(crate) mod danger;
mod effects;
pub mod entity;
mod events;
mod fit;
mod gained;
mod group;
mod habit;
mod merge;
pub(crate) mod motion;
mod orbit;
mod outlook;
mod pace;
mod packet;
mod past;
pub(crate) mod path;
mod protection;
mod push;
mod reading;
mod resolve;
mod rooms;
pub(crate) mod route;
mod split;
mod swing;
mod tags;
mod transfer;
pub(crate) mod trip;
mod way;
mod wear;
pub(crate) mod zone;

use entity::{AddedProfile, Detail, Entity, EntityEffect, Fact, OwnTag, OwnValue, TagChange};

// An act noted, who does it and the fact behind it.
type Pending = (
    Id<Profile>,
    Id<Entity>,
    Option<Id<Fact>>,
    Option<entity::Aim>,
);

pub use access::{Access, Way};
pub use effects::{ALL_MEMBERS, ActiveEffect, Applied, EffectSource, EffectStatus};
pub use group::{Group, Part, Temperament};
pub use motion::Phases;
pub use orbit::{Orbit, Position};
pub use outlook::{Outlook, ValueRead};
pub use past::Total;
pub use path::Leg;
pub use protection::Damage;
pub(crate) use protection::properties as protection_properties;
pub use push::{Push, Source};
pub use resolve::{Answer, Resolution, Step};
pub use route::Stage;
pub use split::Camps;
pub use tags::{EffectiveTag, TagSource};
pub use trip::Trip;
pub use zone::Zone;

/// Why a change or a question about an entity was refused. Nothing changes then.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EntityError {
    /// A degree past the whole.
    #[error("a degree goes from 0 to 100, not {0}")]
    Degree(u8),
    /// The region holds no such entity.
    #[error("there is no entity {0:?} in this region")]
    UnknownEntity(Id<Entity>),
    /// The catalogue holds no such profile.
    #[error("there is no profile {0:?}")]
    UnknownProfile(Id<Profile>),
    /// One is put only in a place, and this is none and holds none.
    #[error("{0:?} is not a place and holds no room")]
    NotAPlace(Id<Entity>),
    /// The catalogue holds no such property.
    #[error("there is no property {0:?}")]
    UnknownProperty(Id<Property>),
    /// The type of the entity does not have that property.
    #[error("the type of this entity has no property {0:?}")]
    NotItsProperty(Id<Property>),
    /// A group of nobody.
    #[error("a group has at least one member")]
    EmptyGroup,
    /// Only a group has parts and subgroups.
    #[error("{0:?} is not a group")]
    NotAGroup(Id<Entity>),
    /// Only a bar has segments to spread members over.
    #[error("{0:?} is not a bar")]
    NotABar(Id<Property>),
    /// Nothing says where the segments of a bar start.
    #[error("the world has no rules, so no segments")]
    NoSegments,
    /// The rest of the members are at the middle segment: it is not written.
    #[error("there is no segment {0} to put members in")]
    Segment(i8),
    /// More members in the segments than the group counts.
    #[error("{placed} members are placed in a group of {headcount}")]
    TooManyPlaced {
        /// Members in the segments written.
        placed: u64,
        /// Members of the group.
        headcount: u32,
    },
    /// The catalogue holds no such tag.
    #[error("there is no tag {0:?}")]
    UnknownTag(Id<Tag>),
    /// The catalogue holds no such effect.
    #[error("there is no effect {0:?}")]
    UnknownEffect(Id<Effect>),
    /// Nothing lives in, or is at, what no longer exists.
    #[error("{0:?} no longer exists")]
    Ended(Id<Entity>),
    /// Already on the way somewhere.
    #[error("{0:?} is on its way somewhere")]
    Travelling(Id<Entity>),
    /// Already at the destination.
    #[error("{0:?} is already there")]
    AlreadyThere(Id<Entity>),
    /// Nothing gives it a speed.
    #[error("{0:?} has no speed to travel at")]
    CannotTravel(Id<Entity>),
    /// A place, or the way to it, is shut to whoever asks.
    #[error("{0:?} is closed to it")]
    Shut(Id<Entity>),
    /// The crossing is farther than it reaches.
    #[error("{0:?} cannot reach that far")]
    TooFar(Id<Entity>),
    /// It carries more than the crossing takes.
    #[error("{0:?} carries too many for this crossing")]
    TooMany(Id<Entity>),
    /// It is too large or too small for the passage.
    #[error("{0:?} is not of a size this passage takes")]
    WrongSize(Id<Entity>),
    /// The hull of a ship is gone.
    #[error("entity {0:?} is broken down")]
    Broken(Id<Entity>),
    /// The traveller has nothing of what the passage accepts.
    #[error("this passage accepts nothing that {0:?} has")]
    NotAccepted(Id<Entity>),
    /// The wait is longer than it accepts.
    #[error("{0:?} would wait longer than it accepts")]
    TooLong(Id<Entity>),
    /// Something lets no one through, and no curve goes round it.
    #[error("{0:?} has no way through")]
    NoWay(Id<Entity>),
    /// An entity would live, or be, inside itself.
    #[error("this would put {0:?} inside itself")]
    InsideItself(Id<Entity>),
    /// A value outside the limits of the property for this entity.
    #[error("{value} is outside the limits {min} to {max}")]
    OutOfLimits {
        /// The value refused.
        value: Value,
        /// The lowest allowed.
        min: Value,
        /// The highest allowed.
        max: Value,
    },
}

/// Everything that exists in one star system, in ordered tables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Region {
    id: RegionId,
    detail: Detail,
    created: u64,
    entities: BTreeMap<Id<Entity>, Entity>,
    profiles: BTreeMap<(Id<Entity>, Id<Profile>), AddedProfile>,
    tags: BTreeMap<(Id<Entity>, Id<Tag>), OwnTag>,
    values: BTreeMap<(Id<Entity>, Id<Property>), OwnValue>,
    // What a home gave to who has been parted from it, for as long as it is away.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    remembered: BTreeMap<(Id<Entity>, Id<Property>), Value>,
    // The entities that stand for many. Left out when empty, as the parts are, so that a world
    // without a group is written as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    groups: BTreeMap<Id<Entity>, group::Group>,
    // The members of a group by temperament, for each bar they are not all alike on.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parts: BTreeMap<group::Segment, group::Part>,
    // Who among a group does the act noted for it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    turnouts: BTreeMap<(Id<Profile>, Id<Entity>), crowd::Turnout>,
    effects: BTreeMap<(Id<Entity>, Id<Effect>), EntityEffect>,
    facts: BTreeMap<Id<Fact>, Fact>,
    // How often each act was done, for the years whose facts are no longer kept.
    #[serde(default)]
    totals: BTreeMap<past::Summed, u64>,
    // Acts whose triggers held at the last beat: they happen at the next.
    pending: Vec<Pending>,
    // Until when an act cannot happen again to an actor.
    waits: BTreeMap<(Id<Profile>, Id<Entity>), GameTime>,
    // The last fact that moved a property of an entity.
    causes: BTreeMap<(Id<Entity>, Id<Property>), Id<Fact>>,
    // The last to have moved each value of a place by much.
    #[serde(default)]
    movers: BTreeMap<(Id<Entity>, Id<Property>), aim::Mover>,
    // How each value that moved turns back and forth.
    swings: BTreeMap<(Id<Entity>, Id<Property>), swing::Swing>,
    // How much of each push that wears or worsens each entity has got used to.
    // Left out when empty, so that a world saved before it loads.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    habits: BTreeMap<(Id<Entity>, Id<Link>), i64>,
    // How used each entity is to what an act changes for it.
    #[serde(default)]
    act_habits: BTreeMap<habit::Kept, habit::ActHabit>,
    // The bodies that turn around another, or stay beside it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    orbits: BTreeMap<Id<Entity>, orbit::Orbit>,
    // Who is on the way somewhere.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    trips: BTreeMap<Id<Entity>, trip::Trip>,
    // What shuts the places that are not open.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    access: BTreeMap<Id<Entity>, access::Access>,
    // The ways between two places, the lower identifier first.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ways: BTreeMap<(Id<Entity>, Id<Entity>), access::Way>,
    // The line at each way that lets only so many in, by the same pair as the way.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    lines: BTreeMap<(Id<Entity>, Id<Entity>), Line>,
    // Who has left its place since the world last looked: it may have lost its place in the line
    // at a passage.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    departed: BTreeSet<Id<Entity>>,
    // Who waits at the door of a way, and for what.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    queued: BTreeMap<Id<Entity>, trip::Queued>,
    // How long one accepts to wait, as the world sets it.
    #[serde(default)]
    transit: Transit,
    // The zones of space around an entity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    zones: BTreeMap<Id<Entity>, Vec<zone::Zone>>,
    // Only the ships a shock has struck.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    damaged: BTreeMap<Id<Entity>, protection::Damage>,
    // Whether the last save holds the region as it is. Not part of the world.
    #[serde(skip)]
    saved: bool,
    // Aboard a voyage, while its day is computed: who travels, and so never ends in another.
    #[serde(skip)]
    leads: Option<Id<Entity>>,
}

// Which of the two ways one entity is inside another.
#[derive(Clone, Copy)]
enum Within {
    Home,
    Location,
}

impl Within {
    fn of(self, entity: &Entity) -> Option<Id<Entity>> {
        match self {
            Self::Home => entity.lives_in_id,
            Self::Location => entity.located_in_id,
        }
    }
}

// The degree of a profile held in full.
pub(crate) const FULL_DEGREE: u8 = 100;

impl Region {
    /// An empty region, computed in detail from `now`.
    pub fn new(id: RegionId, now: GameTime) -> Self {
        Self {
            id,
            detail: Detail::detailed(now),
            created: 0,
            entities: BTreeMap::new(),
            profiles: BTreeMap::new(),
            tags: BTreeMap::new(),
            values: BTreeMap::new(),
            remembered: BTreeMap::new(),
            groups: BTreeMap::new(),
            parts: BTreeMap::new(),
            turnouts: BTreeMap::new(),
            effects: BTreeMap::new(),
            facts: BTreeMap::new(),
            totals: BTreeMap::new(),
            pending: Vec::new(),
            waits: BTreeMap::new(),
            causes: BTreeMap::new(),
            movers: BTreeMap::new(),
            swings: BTreeMap::new(),
            habits: BTreeMap::new(),
            act_habits: BTreeMap::new(),
            orbits: BTreeMap::new(),
            trips: BTreeMap::new(),
            lines: BTreeMap::new(),
            departed: BTreeSet::new(),
            queued: BTreeMap::new(),
            transit: Transit::default(),
            access: BTreeMap::new(),
            ways: BTreeMap::new(),
            zones: BTreeMap::new(),
            damaged: BTreeMap::new(),
            saved: false,
            leads: None,
        }
    }

    /// The number of the region.
    pub fn id(&self) -> RegionId {
        self.id
    }

    /// Whether nothing changed since the last save.
    pub fn is_saved(&self) -> bool {
        self.saved
    }

    pub(crate) fn mark_saved(&mut self) {
        self.saved = true;
    }

    /// How finely the region is computed.
    pub fn detail(&self) -> Detail {
        self.detail
    }

    /// The entities that still exist, by identifier.
    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities
            .values()
            .filter(|entity| entity.ended_at.is_none())
    }

    /// Every entity the region ever held, those that ended included: their names stay taken.
    pub fn all_entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities.values()
    }

    /// The entity with that identifier.
    pub fn entity(&self, id: Id<Entity>) -> Result<&Entity, EntityError> {
        self.entities.get(&id).ok_or(EntityError::UnknownEntity(id))
    }

    /// What the entity itself wrote about a tag, if it did.
    pub fn own_tag(&self, id: Id<Entity>, tag: Id<Tag>) -> Option<&OwnTag> {
        self.tags.get(&(id, tag))
    }

    /// The profiles added to an entity after its birth, by identifier.
    pub fn added_profiles(
        &self,
        id: Id<Entity>,
    ) -> impl Iterator<Item = (Id<Profile>, AddedProfile)> {
        self.profiles
            .range((id, Id::from_bits(0))..=(id, Id::from_bits(u64::MAX)))
            .map(|(&(_, profile), &added)| (profile, added))
    }

    /// Makes a new entity born from a profile.
    pub fn create(
        &mut self,
        catalog: &Catalog,
        name: Option<String>,
        birth_profile: Id<Profile>,
        now: GameTime,
    ) -> Result<Id<Entity>, EntityError> {
        known_profile(catalog, birth_profile)?;
        self.saved = false;
        self.created += 1;
        let id = Id::new(self.id, self.created);
        let entity = Entity {
            id,
            name,
            birth_profile_id: birth_profile,
            born_at: now,
            ended_at: None,
            lives_in_id: None,
            located_in_id: None,
        };
        self.entities.insert(id, entity);
        self.furnish(catalog, id, now)?;
        Ok(id)
    }

    /// Sets where an entity lives: a group or a place whose values it takes.
    pub fn set_home(
        &mut self,
        id: Id<Entity>,
        home: Option<Id<Entity>>,
    ) -> Result<(), EntityError> {
        self.check_within(Within::Home, id, home)?;
        self.entity_mut(id)?.lives_in_id = home;
        self.remembered.retain(|key, _| key.0 != id);
        self.saved = false;
        Ok(())
    }

    /// Sets where an entity is.
    pub fn set_location(
        &mut self,
        id: Id<Entity>,
        place: Option<Id<Entity>>,
    ) -> Result<(), EntityError> {
        self.check_still(id)?;
        self.check_within(Within::Location, id, place)?;
        // Without an orbit its position is counted from where it is: that must not come back.
        if let Some(place) = place
            && self.orbit(id).is_none()
        {
            self.check_anchor(id, place)?;
        }
        // Moved by hand, it is no longer where it stopped.
        if let Some(damage) = self.damaged.get_mut(&id) {
            damage.adrift = None;
        }
        self.entity_mut(id)?.located_in_id = place;
        self.departed.insert(id);
        self.saved = false;
        Ok(())
    }

    /// Adds a profile of any type, in full. Adding one it already has changes nothing.
    pub fn add_profile(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        profile: Id<Profile>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let had = self.profiles.get(&(id, profile));
        if had.is_some_and(|had| had.until.is_none()) {
            return Ok(());
        }
        self.add_profile_at(catalog, id, profile, FULL_DEGREE, now)
    }

    /// Adds a profile at a degree from 0 to 100: its effects count for that much. One the
    /// entity already has keeps who gave it first, and its degree only rises: ending the
    /// profile is what lowers it. It ends the added profile of the same family,
    /// if there is one: the birth profile stays.
    pub fn add_profile_at(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        profile: Id<Profile>,
        degree: u8,
        now: GameTime,
    ) -> Result<(), EntityError> {
        self.entity(id)?;
        known_profile(catalog, profile)?;
        if degree > FULL_DEGREE {
            return Err(EntityError::Degree(degree));
        }
        // One that still applies keeps its place, its day and its origin.
        let had = self.profiles.get(&(id, profile));
        let had = had.filter(|had| had.until.is_none());
        let since = had.map_or(now, |had| had.since);
        let kept = had.map(|had| had.rank);
        let degree = had.map_or(degree, |had| had.degree.max(degree));
        let origin_id = had.and_then(|had| had.origin_id);
        let next = self.added_profiles(id).map(|(_, had)| had.rank).max();
        let rank = kept.unwrap_or_else(|| next.map_or(0, |last| last + 1));
        let added = AddedProfile {
            rank,
            since,
            until: None,
            degree,
            origin_id,
        };
        let family = |id| catalog.profile(id).and_then(|profile| profile.family_id);
        if let Some(wanted) = family(profile) {
            let of_entity = (id, Id::from_bits(0))..=(id, Id::from_bits(u64::MAX));
            for (&(_, other), had) in self.profiles.range_mut(of_entity) {
                if other != profile && had.until.is_none() && family(other) == Some(wanted) {
                    had.until = Some(now);
                }
            }
        }
        self.profiles.insert((id, profile), added);
        self.saved = false;
        Ok(())
    }

    /// Puts an effect on an entity, from `now` for as long as the effect lasts.
    pub fn add_effect(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        effect: Id<Effect>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        self.entity(id)?;
        let row = catalog
            .effect(effect)
            .ok_or(EntityError::UnknownEffect(effect))?;
        let put = EntityEffect {
            since: now,
            until: row.duration.map(|duration| now.after(duration)),
            by_id: None,
            packets: Vec::new(),
        };
        self.effects.insert((id, effect), put);
        self.saved = false;
        Ok(())
    }

    /// What happened here or aboard what landed here, by identifier: the oldest first among
    /// those of one system.
    pub fn facts(&self) -> impl Iterator<Item = &Fact> {
        self.facts.values()
    }

    /// The same facts by date, the newest first: what landed from another system is not in the
    /// order of the identifiers.
    pub fn facts_newest_first(&self) -> Vec<&Fact> {
        let mut facts: Vec<_> = self.facts.values().collect();
        facts.sort_by_key(|fact| std::cmp::Reverse((fact.at, fact.id)));
        facts
    }

    /// Adds or removes a tag on one entity, over what its profiles say.
    pub fn set_tag(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        tag: Id<Tag>,
        change: TagChange,
        visibility: Visibility,
    ) -> Result<(), EntityError> {
        self.entity(id)?;
        catalog.tag(tag).ok_or(EntityError::UnknownTag(tag))?;
        let written = OwnTag {
            change,
            visibility,
            cause_id: None,
        };
        self.tags.insert((id, tag), written);
        self.saved = false;
        Ok(())
    }

    /// Gives an entity its own resting value. Its current value starts there.
    pub fn set_own_base(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
        base: Value,
    ) -> Result<(), EntityError> {
        let entity = self.entity(id)?;
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let model = self.model(catalog, entity, property);
        let model = model.ok_or(EntityError::NotItsProperty(property))?;
        let limits = catalog.limits(model, row);
        if base < limits.min || base > limits.max {
            return Err(EntityError::OutOfLimits {
                value: base,
                min: limits.min,
                max: limits.max,
            });
        }
        let own = OwnValue {
            base: Some(base),
            value: base,
        };
        self.values.insert((id, property), own);
        self.saved = false;
        Ok(())
    }

    fn entity_mut(&mut self, id: Id<Entity>) -> Result<&mut Entity, EntityError> {
        self.entities
            .get_mut(&id)
            .ok_or(EntityError::UnknownEntity(id))
    }

    // Refuses a container that is unknown, or that is already inside the entity.
    fn check_within(
        &self,
        within: Within,
        id: Id<Entity>,
        container: Option<Id<Entity>>,
    ) -> Result<(), EntityError> {
        self.entity(id)?;
        let ended = |of| Ok::<_, EntityError>(self.entity(of)?.ended_at.is_some());
        if let Some(container) = container
            && ended(container)?
        {
            return Err(EntityError::Ended(container));
        }
        let mut next = container;
        while let Some(current) = next {
            if current == id {
                return Err(EntityError::InsideItself(id));
            }
            // What is under way will be where it is going: no loop through there either.
            let going = self.trips.get(&current);
            let going = going.filter(|_| matches!(within, Within::Location));
            next = match going {
                Some(trip) => Some(trip.to_id),
                // A home in another system is where the chain stops.
                None => match (self.entities.get(&current), within) {
                    (None, Within::Home) => None,
                    _ => within.of(self.entity(current)?),
                },
            };
        }
        Ok(())
    }
}

fn known_profile(catalog: &Catalog, id: Id<Profile>) -> Result<(), EntityError> {
    match catalog.profile(id) {
        Some(_) => Ok(()),
        None => Err(EntityError::UnknownProfile(id)),
    }
}

#[cfg(test)]
mod tests;
