//! The shape of a content file. An unknown field is refused, so a typo cannot pass unseen.

use std::collections::BTreeMap;

use serde::Deserialize;
use sim::catalog::records::{Carrier, Gesture, PropertyKind, Visibility};

/// One content file, or several put together.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct File {
    /// The `[[property]]` tables.
    pub property: Vec<PropertyEntry>,
    /// The `[[tag]]` tables.
    pub tag: Vec<NamedEntry>,
    /// The `[[profile_type]]` tables.
    pub profile_type: Vec<TypeEntry>,
    /// The `[[profile_family]]` tables.
    pub profile_family: Vec<FamilyEntry>,
    /// The `[[profile]]` tables.
    pub profile: Vec<ProfileEntry>,
    /// The `[[entity]]` tables: what a new world starts with.
    pub entity: Vec<EntityEntry>,
}

impl File {
    /// Adds the rows of another file.
    pub fn append(&mut self, mut other: Self) {
        self.property.append(&mut other.property);
        self.tag.append(&mut other.tag);
        self.profile_type.append(&mut other.profile_type);
        self.profile_family.append(&mut other.profile_family);
        self.profile.append(&mut other.profile);
        self.entity.append(&mut other.entity);
    }
}

/// A property. Numbers are whole points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyEntry {
    /// The name shown.
    pub name: String,
    /// `bar`, `slow_bar` or `number`.
    pub kind: PropertyKind,
    /// `mind` or `body`.
    pub carried_by: Carrier,
    /// The lowest value.
    pub min: i64,
    /// The highest value.
    pub max: i64,
    /// The most it moves in a day.
    pub speed: i64,
    /// The value of an average human.
    #[serde(default = "human_average")]
    pub reference: i64,
}

fn human_average() -> i64 {
    10
}

/// A row that is only a name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedEntry {
    /// The name shown.
    pub name: String,
}

/// What a profile can describe.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeEntry {
    /// The name shown.
    pub name: String,
    /// The names of the properties that concern it.
    pub properties: Vec<String>,
}

/// A family of profiles.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyEntry {
    /// The name shown.
    pub name: String,
    /// The name of its profile type.
    #[serde(rename = "type")]
    pub type_name: String,
}

/// What a profile says about one property, in whole points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleEntry {
    /// The starting value.
    pub base: Option<i64>,
    /// The lowest value.
    pub min: Option<i64>,
    /// The highest value.
    pub max: Option<i64>,
    /// The most it moves in a day.
    pub speed: Option<i64>,
}

/// A tag of a profile: its name alone gives a visible tag.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagEntry {
    /// The name of the tag.
    pub tag: String,
    /// What the profile does with it.
    #[serde(default = "gives")]
    pub gesture: Gesture,
    /// How easy it is to notice.
    #[serde(default = "visible")]
    pub visibility: Visibility,
}

fn gives() -> Gesture {
    Gesture::Gives
}

fn visible() -> Visibility {
    Visibility::Visible
}

/// A profile.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileEntry {
    /// The name shown.
    pub name: String,
    /// The name of its profile type.
    #[serde(rename = "type")]
    pub type_name: String,
    /// The name of its family.
    pub family: Option<String>,
    /// The name of its parent. Only the root of a type has none.
    pub parent: Option<String>,
    /// Its values, by property name.
    #[serde(default)]
    pub values: BTreeMap<String, RuleEntry>,
    /// Its tags.
    #[serde(default)]
    pub tags: Vec<TagEntry>,
}

/// An entity of the starting world.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityEntry {
    /// Its name, which names it within the content.
    pub name: String,
    /// The name of the profile it is born from.
    pub profile: String,
    /// The name of the entity it lives in.
    pub home: Option<String>,
    /// The name of the entity it is in.
    pub location: Option<String>,
    /// Its own resting values, in whole points, by property name.
    #[serde(default)]
    pub values: BTreeMap<String, i64>,
}
