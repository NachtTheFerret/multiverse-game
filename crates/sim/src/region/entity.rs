//! The rows of a region, named as in the schema.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::records::{Profile, Property, Visibility};
use crate::id::Id;
use crate::time::GameTime;
use crate::value::Value;

/// Anything that exists: a character, a place, a ship.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    /// Its identifier, kept wherever it goes.
    pub id: Id<Entity>,
    /// Its name, if it has one.
    pub name: Option<String>,
    /// The profile it was born from.
    pub birth_profile_id: Id<Profile>,
    /// When it came to be.
    pub born_at: GameTime,
    /// When it died or was destroyed.
    pub ended_at: Option<GameTime>,
    /// The group or place it takes its missing values from.
    pub lives_in_id: Option<Id<Entity>>,
    /// Where it is.
    pub located_in_id: Option<Id<Entity>>,
}

/// A profile gained after birth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddedProfile {
    /// Since when.
    pub since: GameTime,
    /// Until when, if it ended.
    pub until: Option<GameTime>,
    /// How strongly it applies, from 0 to 100.
    pub degree: u8,
    /// Who put it, when an entity did: who bit, who cursed.
    pub origin_id: Option<Id<Entity>>,
    /// The order in which the entity gained it, which tells apart those gained at one moment.
    pub rank: u32,
}

/// An effect put on one entity. Putting it again starts it over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityEffect {
    /// Since when.
    pub since: GameTime,
    /// When it stops, if it does.
    pub until: Option<GameTime>,
    /// Whose act put it, when one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_id: Option<Id<Entity>>,
    /// The members who have it, when only a part of a group does, in packets that end
    /// together, the oldest first. None when the whole entity has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packets: Vec<Packet>,
}

/// Members of a group who were given an effect at about the same time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packet {
    /// How many they are.
    pub members: u32,
    /// When the first of them was given it.
    pub since: GameTime,
    /// When it stops for all of them, if it does.
    pub until: Option<GameTime>,
    /// The bar whose temperaments tell them apart, when they were not drawn from the whole
    /// group alike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Id<Property>>,
    /// How many of them are in each segment of that bar.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<i8, u32>,
}

/// Something that happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    /// Its identifier.
    pub id: Id<Fact>,
    /// What was done.
    pub act_profile_id: Id<Profile>,
    /// By whom.
    pub actor_id: Id<Entity>,
    /// Where.
    pub place_id: Option<Id<Entity>>,
    /// When.
    pub at: GameTime,
    /// The fact that last moved a value this one depends on.
    pub cause_id: Option<Id<Fact>>,
    /// Who it was aimed at, if something outside the actor pushed it there.
    pub aim: Option<Aim>,
    /// How many did it, when the actor is a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<u32>,
}

/// Who an act was aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aim {
    /// A neighbour, a place or whoever made the place push.
    pub entity_id: Id<Entity>,
    /// The link whose push named it.
    pub link_id: Id<crate::catalog::records::Link>,
}

/// What one entity does with a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TagChange {
    /// It has the tag.
    Adds,
    /// It does not have it.
    Removes,
}

/// A tag written on one entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTag {
    /// What it does.
    pub change: TagChange,
    /// How easy it is to notice.
    pub visibility: Visibility,
    /// Who is behind it, when an entity is.
    pub cause_id: Option<Id<Entity>>,
}

/// A value that differs from what the profiles give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnValue {
    /// Its own resting value, if it has one.
    pub base: Option<Value>,
    /// The current value, before effects.
    pub value: Value,
}

/// Whether a region is computed one entity at a time or as averages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailState {
    /// Averages only.
    Summary,
    /// Every entity.
    Detailed,
}

/// How finely a region is computed, and since when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detail {
    /// The current state.
    pub state: DetailState,
    /// Since when.
    pub since: GameTime,
}

impl Detail {
    pub(super) fn detailed(since: GameTime) -> Self {
        Self {
            state: DetailState::Detailed,
            since,
        }
    }
}
