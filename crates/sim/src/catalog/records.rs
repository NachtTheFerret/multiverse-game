//! The rows of the catalogue, named as in the database.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::value::Value;

/// How a property behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyKind {
    /// From -100 to 100, such as anger.
    Bar,
    /// A bar that moves slowly both ways, such as karma.
    SlowBar,
    /// A number from zero up, such as strength.
    Number,
}

/// Whether a property stays with the person or with the body it lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Carrier {
    /// It follows the person.
    Mind,
    /// It belongs to the body.
    Body,
}

/// Something measured on entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    /// Its identifier.
    pub id: Id<Property>,
    /// The name shown.
    pub name: String,
    /// How it behaves.
    pub kind: PropertyKind,
    /// Who carries it.
    pub carried_by: Carrier,
    /// The lowest value, unless a profile says otherwise.
    pub default_min: Value,
    /// The highest value, unless a profile says otherwise.
    pub default_max: Value,
    /// The most a value moves in a day, unless a profile says otherwise.
    pub default_speed: Value,
    /// The value of an average human, which links compare a number to.
    pub reference: Value,
}

/// A word that says what something is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    /// Its identifier.
    pub id: Id<Tag>,
    /// The name shown.
    pub name: String,
}

/// What a profile can describe, such as characters or places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileType {
    /// Its identifier.
    pub id: Id<ProfileType>,
    /// The name shown.
    pub name: String,
    /// The properties that concern it. Any other does not exist for its entities.
    pub properties: BTreeSet<Id<Property>>,
}

/// A group of profiles of one type, such as species.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileFamily {
    /// Its identifier.
    pub id: Id<ProfileFamily>,
    /// The type it belongs to.
    pub type_id: Id<ProfileType>,
    /// The name shown.
    pub name: String,
}

/// What a profile says about one property. Anything left empty comes from the parent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyRule {
    /// The value the property comes back to.
    pub base: Option<Value>,
    /// The lowest value.
    pub min: Option<Value>,
    /// The highest value.
    pub max: Option<Value>,
    /// The most the value moves in a day.
    pub speed: Option<Value>,
}

/// What a profile does with a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// The entity has the tag.
    Gives,
    /// The entity does not have it.
    Removes,
    /// The entity seems to have it.
    Shows,
    /// The entity seems not to have it.
    Masks,
}

/// How easy a tag is to notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Anyone sees it.
    Visible,
    /// One has to look.
    Discreet,
    /// Nothing shows.
    Hidden,
}

/// A tag a profile gives or takes away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTag {
    /// The tag.
    pub tag_id: Id<Tag>,
    /// What the profile does with it.
    pub gesture: Gesture,
    /// How easy it is to notice.
    pub visibility: Visibility,
}

/// A model that entities take their values from. A profile never changes once it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Its identifier.
    pub id: Id<Profile>,
    /// The name shown.
    pub name: String,
    /// What it describes.
    pub type_id: Id<ProfileType>,
    /// Its family, if it has one.
    pub family_id: Option<Id<ProfileFamily>>,
    /// The profile it completes. Only the root of a type has none.
    pub parent_id: Option<Id<Profile>>,
    /// What it says about properties.
    pub values: BTreeMap<Id<Property>, PropertyRule>,
    /// Its tags.
    pub tags: Vec<ProfileTag>,
}
