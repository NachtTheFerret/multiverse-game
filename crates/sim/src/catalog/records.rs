//! The rows of the catalogue, named as in the database.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::value::Value;

/// How a property behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyKind {
    /// Between the bounds of a bar, on both sides of zero, such as anger.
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
    /// The speed, unless a profile says otherwise: the most a number moves in a day, and for a
    /// bar also the percentage of the way left that it covers.
    pub default_speed: Value,
    /// The value of an average human, which links compare a number to.
    pub reference: Value,
    /// What of the one who lives with a bar makes it move faster or slower.
    #[serde(default)]
    pub pacing: Pacing,
    /// Whether two camps on it split a group. Kept for the differences that divide for good.
    #[serde(default)]
    pub splits_groups: bool,
}

/// Which way a property of an entity changes the speed of one of its bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum More {
    /// The more of it, the faster the bar moves.
    Faster,
    /// The more of it, the slower.
    Slower,
}

/// The property that changes a speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaceOf {
    /// The property of the entity whose bar moves.
    pub property_id: Id<Property>,
    /// Which way it changes the speed.
    pub more: More,
}

/// What changes the speed of a bar, each way on its own; nothing leaves the speed as written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pacing {
    /// As the bar leaves zero.
    pub rise: Option<PaceOf>,
    /// As it comes back towards zero.
    pub fall: Option<PaceOf>,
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
    /// Whether the profile gives the property to those who take it, or takes it away. Left
    /// empty, the type and the parents decide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has: Option<bool>,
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

/// The numbers that keep what is too large from setting out for a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Docking {
    /// How large a traveller is.
    pub size_property_id: Id<Property>,
    /// The largest a place takes. A place without the number, or at zero, takes any.
    pub largest_property_id: Id<Property>,
}

/// How captains draw their ways, each their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ways {
    /// The least and the most room a captain keeps around what lets no one through, in percent
    /// of its radius.
    pub margin: [u16; 2],
    /// What each point of its size adds to that room, in percent, when places have sizes.
    #[serde(default)]
    pub margin_per_size: u16,
    /// The most a way is bowed to a side, in percent of its length.
    #[serde(default)]
    pub bulge: u8,
    /// How far the sharpest of a bow moves towards one end, in percent.
    #[serde(default)]
    pub skew: u8,
    /// How much longer, in percent, a way on one side may be and still be the one liked.
    #[serde(default)]
    pub side: u8,
    /// The least and the most a line is bent: a heavy ship turns long and early, a light one
    /// keeps straight and turns short.
    #[serde(default = "Ways::default_sweep")]
    pub sweep: [u16; 2],
}

impl Ways {
    /// What a line is bent without anything written.
    pub fn default_sweep() -> [u16; 2] {
        [1_500, 1_500]
    }
}

/// The numbers of a ship that shocks are taken on; one left out protects nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protection {
    /// The hull it has when whole.
    pub hull_property_id: Option<Id<Property>>,
    /// The most its shield holds.
    pub shield_property_id: Option<Id<Property>>,
    /// The points its shield gets back in a day.
    pub recharge_property_id: Option<Id<Property>>,
    /// The seconds its shield takes to come up on leaving a mode that lowers it.
    #[serde(default)]
    pub raise_property_id: Option<Id<Property>>,
    /// Above zero, its shield stays up in the modes that lower shields.
    #[serde(default)]
    pub kept_property_id: Option<Id<Property>>,
}

/// The acts noted of those who travel; one left out notes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TripActs {
    /// Whoever gets where they set out for.
    pub arrived: Option<Id<Profile>>,
    /// Whoever finds no way through the zones, and stays.
    pub no_way: Option<Id<Profile>>,
    /// Whoever finds a door shut to them, or too small for them, and stays.
    pub shut: Option<Id<Profile>>,
    /// A ship harmed in a dangerous zone, or one who was harmed by a way.
    pub harmed: Option<Id<Profile>>,
    /// A ship that breaks down: its call for help.
    #[serde(default)]
    pub broken: Option<Id<Profile>>,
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
    /// For an act: what makes it happen by itself.
    pub trigger_id: Option<Id<Trigger>>,
    /// For an act: whether it is aimed at someone. A vigil or a day of work is not.
    #[serde(default)]
    pub aims: bool,
    /// For an act: whether its facts are kept one by one for ever.
    #[serde(default)]
    pub kept: bool,
    /// The places born inside whoever is born from it, in order. Its parent's without them.
    #[serde(default)]
    pub rooms: Vec<Room>,
}

/// A place that a profile writes inside what is born from it, as a cabin in a ship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    /// Its name within its holder.
    pub name: String,
    /// The profile it is born from.
    pub profile_id: Id<Profile>,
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

impl Modifier {
    /// The property it touches, unless it cancels an effect.
    pub fn property(&self) -> Option<Id<Property>> {
        match *self {
            Self::Add { property, .. }
            | Self::AddMin { property, .. }
            | Self::AddMax { property, .. }
            | Self::AddSpeed { property, .. }
            | Self::Percent { property, .. }
            | Self::CutProperty { property } => Some(property),
            Self::CutEffect { .. } => None,
        }
    }
}

/// Whom an effect reaches, seen from what has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// What has it, and nothing else.
    #[default]
    #[serde(rename = "self")]
    Itself,
    /// Those in it, at any depth.
    Present,
    /// Those who live in it, or in a place inside it.
    Residents,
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
    /// What it does as long as it lasts.
    pub modifiers: Vec<Modifier>,
    /// What it does once, when it happens: all of it, or nothing.
    pub actions: Vec<Action>,
    /// Whom it reaches. Its tags then say which of them it counts for.
    pub reach: Reach,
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

/// How the strength of a bar that is a source grows with its value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    /// By whole levels: it jumps where a segment starts.
    #[default]
    Steps,
    /// Little by little: a whole level in the middle of each segment, a straight line between.
    Gradual,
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
    /// With `contents`: reads where the pushed entity is, not where it lives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
    /// For a link between contacts: the number of the place they are at that scales the push.
    /// Its reference is felt in full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_property_id: Option<Id<Property>>,
    /// How a bar it reads weighs: by steps or little by little. A number is always gradual.
    #[serde(default)]
    pub response: Response,
    /// How its push changes as it goes on; none keeps it as it is for ever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wear: Option<Wear>,
}

/// Which way a property of the pushed entity moves the time a push takes to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stretch {
    /// The more of it, the sooner.
    Shorter,
    /// The more of it, the later.
    Longer,
}

/// Which pushes of a link get worse as they go on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Worsens {
    /// Those that push a value up.
    Up,
    /// Those that push it down.
    Down,
    /// Both.
    #[default]
    Both,
}

/// What a push becomes for the one who lives with it: it wears out, or it gets worse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wear {
    /// What is left of the push in the long run, in percent: under 100 it wears out, over 100
    /// it gets worse.
    pub lasting: u16,
    /// Which of its pushes get worse, when `lasting` is over 100. Any push may wear out.
    #[serde(default)]
    pub worsens: Worsens,
    /// Days to get used to it: it is nearly all done after three times that.
    pub days: u32,
    /// Days to forget it once the push drops.
    pub recover_days: u32,
    /// The property of the pushed entity that changes `days`, and which way.
    pub days_property_id: Option<(Id<Property>, Stretch)>,
    /// A push that is new wakes a little the worn ones of the same theme.
    pub theme: Option<String>,
}

/// The numbers that say how a traveller handles. Without them, it is at its speed at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handling {
    /// How fast it speeds up, in metres a second each second.
    pub acceleration: Option<Id<Property>>,
    /// How fast its front thrusters stop it, in the same unit. Without them, it turns round.
    pub front_braking: Option<Id<Property>>,
    /// The seconds it takes to turn round.
    pub turn: Option<Id<Property>>,
}

/// A further way of moving, as cruising with a special engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    /// The number that says how fast a traveller goes in it, in kilometres an hour. Who has
    /// none cannot.
    pub speed: Id<Property>,
    /// What it accelerates, brakes and turns with in it.
    #[serde(default)]
    pub handling: Handling,
    /// The number of a body that says how far off it, in kilometres, this mode cannot be used.
    pub clear_of: Option<Id<Property>>,
    /// What the danger of zones is multiplied by in it: one is as in the ordinary way.
    #[serde(default = "Mode::as_ordinary")]
    pub danger: u8,
    /// Whether shields are down in it, but for the ships that keep theirs up.
    #[serde(default)]
    pub lowers_shields: bool,
}

impl Mode {
    /// The danger of a mode when the content says nothing.
    pub const fn as_ordinary() -> u8 {
        1
    }
}

/// The settings of the whole world that values follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// The lowest and the highest a bar goes.
    #[serde(default = "Rules::default_bar")]
    pub bar: [Value; 2],
    /// Where each level of a bar starts, on either side of zero, in order.
    pub levels: Vec<Value>,
    /// The number that says how fast something travels, in kilometres an hour. Without it,
    /// nothing travels.
    #[serde(default)]
    pub speed_property_id: Option<Id<Property>>,
    /// The tag of a place: one is put only in what has it. Without it, in anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_tag_id: Option<Id<Tag>>,
    /// How large a place takes. Without it, everything goes everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docking: Option<Docking>,
    /// What shocks are taken on.
    #[serde(default)]
    pub protection: Protection,
    /// How captains draw their ways. Without it, a way is straight unless something bars it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ways: Option<Ways>,
    /// The acts noted of those who travel.
    #[serde(default)]
    pub trip_acts: TripActs,
    /// What a traveller accelerates, brakes and turns with.
    #[serde(default)]
    pub handling: Handling,
    /// Further ways of moving through space, taken where they are quicker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Mode>,
    /// The chance of harm in a day, in percent, a ship takes without being ordered to: past
    /// it, it goes round the zone.
    #[serde(default = "Rules::default_accepted_risk")]
    pub accepted_risk: u8,
    /// The number of a ship that is the risk it accepts itself, in percent a day; a ship
    /// without it written accepts the risk of the world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_property_id: Option<Id<Property>>,
    /// Days in one year of game time.
    #[serde(default = "Rules::default_days_per_year")]
    pub days_per_year: u16,
    /// A bar moving away from zero keeps `(resistance - size) / resistance` of its speed.
    pub resistance: Value,
    /// How strongly one reacts for each segment of a bar, from the lowest level to the highest,
    /// zero in the middle, in thousandths.
    /// Zero ignores the source, a negative one turns the push around.
    pub reactions: Vec<i64>,
    /// The most a source weighs, in levels or references.
    pub max_intensity: u8,
    /// The most a number makes one react, in references.
    pub max_sensitivity: u8,
    /// The share of its pace, in percent, a value keeps each time it turns back soon after
    /// turning back. 100 lets it swing for ever.
    pub turn_keeps: u8,
    /// The least pace, in percent, that turning back leaves.
    pub slowest: u8,
    /// Days without turning back after which a value has all its pace again.
    pub calm_days: u16,
    /// The share, in percent, of what is new in a theme that wakes the worn pushes of it.
    #[serde(default = "Rules::default_revive")]
    pub revive: u8,
    /// The most a push can get worse, in percent.
    #[serde(default = "Rules::default_most_lasting")]
    pub most_lasting: u16,
    /// The least and the most a property changes a number of days, in percent.
    #[serde(default = "Rules::default_days_ratio")]
    pub days_ratio: [u16; 2],
    /// The least and the most a property changes a risk, in percent.
    #[serde(default = "Rules::default_risk_ratio")]
    pub risk_ratio: [u16; 2],
    /// Days during which whoever moved a place can still be blamed for what it pushes.
    #[serde(default = "Rules::default_author_days")]
    pub author_days: u32,
    /// Years during which every fact is kept; older ones are only counted.
    #[serde(default = "Rules::default_fact_years")]
    pub fact_years: u16,
    /// Days over which what a group does is told as one fact.
    #[serde(default = "Rules::default_tally_days")]
    pub tally_days: u16,
    /// The most times a day a field of rocks may strike one ship, however large.
    #[serde(default = "Rules::default_most_strikes")]
    pub most_strikes: u16,
    /// The most packets the members of a group who hold an effect are kept in.
    #[serde(default = "Rules::default_effect_packets")]
    pub effect_packets: u16,
    /// Days between two checks of the groups that split. Zero never checks.
    #[serde(default = "Rules::default_sorting_days")]
    pub sorting_days: u16,
    /// The share of its members, in percent, a group needs far on each side of a bar to split.
    #[serde(default = "Rules::default_split_share")]
    pub split_share: u8,
    /// How many segments from the middle one a member must be past to count as far.
    #[serde(default = "Rules::default_split_segment")]
    pub split_segment: u8,
    /// The most groups that live at one place: past it, none there splits.
    #[serde(default = "Rules::default_groups_per_place")]
    pub groups_per_place: u16,
    /// The most, in points of percent, the share of members in a segment of a bar differs
    /// between two groups that make one.
    #[serde(default = "Rules::default_merge_gap")]
    pub merge_gap: u8,
    /// How many people a crowd doing the same act on the same target in a day weighs as, on a
    /// mood: pairs of people and weight, from one for one, read in between.
    #[serde(default = "Rules::default_crowd_curve")]
    pub crowd_curve: Vec<[u32; 2]>,
    /// The number that says how large a crowd its bearer is used to; none when left out.
    #[serde(default)]
    pub crowd_habit_property_id: Option<Id<Property>>,
    /// How close to its target, in points, a value counts as arrived: it no longer moves as
    /// far as turning back and calm days are concerned.
    #[serde(default = "Rules::default_arrived")]
    pub arrived: u8,
    /// The least and the most a property changes the speed of a bar, in percent.
    #[serde(default = "Rules::default_speed_ratio")]
    pub speed_ratio: [u16; 2],
    /// What each segment of a bar counts for in a number of days or a speed, in percent, laid
    /// out as `reactions`.
    #[serde(default = "Rules::default_day_factors")]
    pub day_factors: Vec<u16>,
}

impl Rules {
    /// The bounds of a bar when the content says nothing.
    pub const fn default_bar() -> [Value; 2] {
        [
            Value::from_thousandths(-100_000),
            Value::from_thousandths(100_000),
        ]
    }

    /// The risk taken when the content says nothing.
    pub const fn default_accepted_risk() -> u8 {
        5
    }

    /// The length of a year when the content says nothing: 52 weeks of 7 days.
    pub const fn default_days_per_year() -> u16 {
        364
    }

    /// The share that wakes worn pushes when the content says nothing.
    pub const fn default_revive() -> u8 {
        17
    }

    /// The most a push gets worse when the content says nothing.
    pub const fn default_most_lasting() -> u16 {
        300
    }

    /// The bounds on a number of days when the content says nothing.
    pub const fn default_days_ratio() -> [u16; 2] {
        [25, 400]
    }

    /// How long facts are kept one by one when the content says nothing.
    pub const fn default_fact_years() -> u16 {
        10
    }

    /// The stretch of one fact of a group when the content says nothing.
    pub const fn default_tally_days() -> u16 {
        30
    }

    /// The most strikes of a day when the content says nothing: one an hour.
    pub const fn default_most_strikes() -> u16 {
        24
    }

    /// The most packets of an effect when the content says nothing.
    pub const fn default_effect_packets() -> u16 {
        10
    }

    /// The days between two checks of the groups when the content says nothing.
    pub const fn default_sorting_days() -> u16 {
        30
    }

    /// The share of each camp that splits a group when the content says nothing.
    pub const fn default_split_share() -> u8 {
        25
    }

    /// The segments past which a member is far when the content says nothing.
    pub const fn default_split_segment() -> u8 {
        1
    }

    /// The difference two groups that make one have at most, when the content says nothing.
    pub const fn default_merge_gap() -> u8 {
        10
    }

    /// What crowds weigh when the content says nothing: ten as three, a thousand as 32.
    pub fn default_crowd_curve() -> Vec<[u32; 2]> {
        vec![[1, 1], [10, 3], [100, 10], [1_000, 32], [10_000, 100]]
    }

    /// The most groups at a place when the content says nothing.
    pub const fn default_groups_per_place() -> u16 {
        20
    }

    /// How long an author stays one when the content says nothing.
    pub const fn default_author_days() -> u32 {
        90
    }

    /// The bounds on a risk when the content says nothing.
    pub const fn default_risk_ratio() -> [u16; 2] {
        [25, 400]
    }

    /// How close counts as arrived when the content says nothing.
    pub const fn default_arrived() -> u8 {
        1
    }

    /// The bounds on what changes a speed when the content says nothing.
    pub const fn default_speed_ratio() -> [u16; 2] {
        [25, 400]
    }

    /// What the segments of a bar count for in days when the content says nothing.
    pub fn default_day_factors() -> Vec<u16> {
        vec![25, 50, 67, 80, 100, 125, 150, 200, 400]
    }
}

/// Who an action is done to, seen from the one who acts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// The one who acts.
    #[default]
    Actor,
    /// The place where it is.
    Place,
    /// Everything at the same place, the actor included.
    Present,
}

/// One thing done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    /// Moves a value by some points.
    Change {
        /// The property.
        property: Id<Property>,
        /// The points, which may be negative.
        amount: Value,
        /// Whether the value it comes back to moves too, so that the change stays.
        lasting: bool,
    },
    /// Gives a tag.
    AddTag {
        /// The tag.
        tag: Id<Tag>,
    },
    /// Takes a tag away.
    RemoveTag {
        /// The tag.
        tag: Id<Tag>,
    },
    /// Puts an effect.
    PutEffect {
        /// The effect.
        effect: Id<Effect>,
    },
    /// Takes away an effect that was put.
    RemoveEffect {
        /// The effect.
        effect: Id<Effect>,
    },
    /// Adds a profile.
    AddProfile {
        /// The profile.
        profile: Id<Profile>,
        /// How much of it, from 0 to 100.
        degree: u8,
    },
    /// Ends an added profile: a cure.
    RemoveProfile {
        /// The profile.
        profile: Id<Profile>,
    },
}

/// How the one an action is done to gets used to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionWear {
    /// The times after which they are used to it.
    pub times: u16,
    /// What they still feel of it then, in percent.
    pub lasting: u8,
    /// Days without it for half of those times to be forgotten.
    pub recover_days: u32,
    /// The property of theirs that changes `recover_days`, and which way.
    pub days_property_id: Option<(Id<Property>, Stretch)>,
}

/// A deed and who it is done to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    /// Who.
    pub on: Target,
    /// Only those with this tag.
    pub with_tag: Option<Id<Tag>>,
    /// What.
    pub deed: Deed,
    /// How the target gets used to it, for a change; none is felt in full every time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wears: Option<ActionWear>,
}

/// Which way a property of the actor moves a risk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sway {
    /// The more of it, the less likely.
    Less,
    /// The more of it, the likelier.
    More,
}

/// What a condition asks of its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// A value of at least that much.
    AtLeast {
        /// The property.
        property: Id<Property>,
        /// The bound.
        value: Value,
    },
    /// A value of at most that much.
    AtMost {
        /// The property.
        property: Id<Property>,
        /// The bound.
        value: Value,
    },
    /// A value past a bound makes it likely: the further, the likelier.
    Risk {
        /// The property.
        property: Id<Property>,
        /// Where the risk starts: none here or before.
        from: Value,
        /// Where it is at its most; below `from` for a risk that grows as the value falls.
        to: Value,
        /// The chance each day at `to`, in ten-thousandths.
        most: u16,
        /// How the chance rises in between: 1 in a straight line, 2 or 3 slowly at first.
        curve: u8,
        /// A number of the actor that lowers or raises the chance.
        with: Option<(Id<Property>, Sway)>,
    },
    /// The tag is there.
    Has {
        /// The tag.
        tag: Id<Tag>,
    },
    /// The tag is not there.
    Lacks {
        /// The tag.
        tag: Id<Tag>,
    },
}

/// One thing that must hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    /// Of whom: the actor or its place.
    pub on: Target,
    /// What.
    pub test: Test,
    /// For a group, the least share of its members it must be true of, in percent. A person is
    /// true of it or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<u8>,
}

/// What makes an act happen once every condition holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    /// Its identifier.
    pub id: Id<Trigger>,
    /// The name shown.
    pub name: String,
    /// All of these.
    pub conditions: Vec<Condition>,
    /// The chance each day, in ten-thousandths.
    pub chance: u16,
    /// Seconds of game time before the same act can happen again to the same actor.
    pub cooldown: u64,
}
