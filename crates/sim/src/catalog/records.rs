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
    /// The effects that whoever takes this profile always has.
    pub effects: BTreeSet<Id<Effect>>,
}

/// Whether an effect needs all its tags, or one of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagMode {
    /// Every tag listed.
    #[default]
    All,
    /// At least one of them.
    Any,
}

/// What an effect does to what is read, for as long as it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    /// Adds points.
    Add {
        /// The property.
        property: Id<Property>,
        /// The points, which may be negative.
        amount: Value,
    },
    /// Adds a percentage, on a number only.
    Percent {
        /// The property.
        property: Id<Property>,
        /// In ten-thousandths: 1 000 is 10 %.
        ratio: i32,
    },
    /// Moves the lowest value an entity can have.
    AddMin {
        /// The property.
        property: Id<Property>,
        /// The points.
        amount: Value,
    },
    /// Moves the highest value.
    AddMax {
        /// The property.
        property: Id<Property>,
        /// The points.
        amount: Value,
    },
    /// Changes the most the value moves in a day.
    AddSpeed {
        /// The property.
        property: Id<Property>,
        /// The points.
        amount: Value,
    },
    /// Cancels every other modifier of a property.
    CutProperty {
        /// The property.
        property: Id<Property>,
    },
    /// Cancels a whole effect: an immunity.
    CutEffect {
        /// The effect cancelled.
        effect: Id<Effect>,
    },
}

/// Something that changes what an entity is for a while. It never changes what is stored:
/// it is counted each time a value is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    /// Its identifier.
    pub id: Id<Effect>,
    /// The name shown.
    pub name: String,
    /// Effects of one family do not add up.
    pub exclusive_family: Option<String>,
    /// Which one of a family stays: the strongest.
    pub strength: u16,
    /// How long it lasts in seconds of game time, or for as long as it is carried.
    pub duration: Option<u64>,
    /// Whether it needs all its tags or one of them.
    pub tag_mode: TagMode,
    /// The tags an entity needs for the effect to apply.
    pub tags: BTreeSet<Id<Tag>>,
    /// What it does.
    pub modifiers: Vec<Modifier>,
}

/// Where a link reads its intensity, seen from the entity it pushes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// The entity itself.
    #[serde(rename = "self")]
    Itself,
    /// The nearest thing it lives in, else is in, that has the property.
    Contents,
    /// The others at the same place.
    Contacts,
    /// What lives in it or is in it.
    Container,
}

/// One property pushing another, day after day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Its identifier.
    pub id: Id<Link>,
    /// The name shown.
    pub name: String,
    /// The property of the source that gives the intensity.
    pub intensity_property_id: Id<Property>,
    /// The property of the pushed entity that makes it react more or less.
    pub sensitivity_property_id: Option<Id<Property>>,
    /// The property pushed.
    pub changed_property_id: Id<Property>,
    /// The points pushed for one level of a bar, or one reference of a number.
    pub coefficient: Value,
    /// Where the source is.
    pub scope: Scope,
    /// Whether the pushed entity then stops copying this value from where it lives.
    pub replaces_copy: bool,
}

/// The settings of the whole world that values follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Where the levels 1 to 4 of a bar start, in order.
    pub levels: [Value; 4],
    /// A bar moving away from zero keeps `(resistance - size) / resistance` of its speed.
    pub resistance: Value,
    /// How strongly one reacts for each segment of a bar, from -4 to 4, in thousandths.
    /// Zero ignores the source, a negative one turns the push around.
    pub reactions: [i64; 9],
    /// The most a source weighs, in levels or references.
    pub max_intensity: u8,
    /// The most a number makes one react, in references.
    pub max_sensitivity: u8,
}
