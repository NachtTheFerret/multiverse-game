//! The catalogue: properties, tags and profiles. It is data written outside the rules, and it
//! is checked whole before anything reads it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::Id;
use crate::value::Value;

pub mod records;

use records::{
    Deed, Effect, Gesture, Handling, Link, Modifier, Profile, ProfileFamily, ProfileType, Property,
    PropertyKind, PropertyRule, Reach, Rules, Scope, Tag, Target, Test, Trigger,
};

// The farthest a bound of a bar goes, so that sums of values cannot overflow.
const WIDEST_BAR: i64 = 1_000_000_000;
// The most levels a bar has on each side.
const MOST_LEVELS: usize = 50;
// A thousand billion points: far past any sense, and no sum of them overflows.
const LARGEST_MODIFIER: u64 = 1_000_000_000_000_000;

/// Why a catalogue was refused. The names are those written by the author.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CatalogError {
    /// Two rows of one table share an identifier or a name.
    #[error("{table} `{name}` is there twice")]
    Twice {
        /// The table.
        table: &'static str,
        /// The name of the second row.
        name: String,
    },
    /// A row names something that does not exist.
    #[error("`{name}` refers to a {table} that does not exist")]
    Unknown {
        /// The row that refers.
        name: String,
        /// The table it refers to.
        table: &'static str,
    },
    /// A profile writes a room that is no place, or that holds rooms itself.
    #[error("a room of profile `{0}` must be a place, named once, with no room of its own")]
    Room(String),
    /// The parents of a profile lead back to it.
    #[error("profile `{0}` is its own ancestor")]
    ParentLoop(String),
    /// A parent or a family belongs to another type.
    #[error("profile `{0}` mixes two profile types")]
    OtherType(String),
    /// A profile gives a value to a property its type does not have.
    #[error("profile `{profile}` sets `{property}`, which its type does not have")]
    NotOfType {
        /// The profile.
        profile: String,
        /// The property.
        property: String,
    },
    /// A percentage on a bar.
    #[error("effect `{effect}`: a percentage is forbidden on the bar `{property}`")]
    PercentOnBar {
        /// The effect.
        effect: String,
        /// The bar.
        property: String,
    },
    /// An amount so large that values could overflow.
    #[error("effect `{0}`: this amount is too large")]
    TooLarge(String),
    /// An effect that lasts no time.
    #[error("effect `{0}` lasts no time")]
    NoTime(String),
    /// World settings that values cannot follow.
    #[error("the rules of the world: {0}")]
    Rules(&'static str),
    /// A degree past the whole.
    #[error("effect `{0}`: a degree goes from 0 to 100")]
    Degree(String),
    /// A link that cannot be followed.
    #[error("link `{name}`: {reason}")]
    Link {
        /// The link.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// An action that cannot be followed.
    #[error("action of effect `{name}`: {reason}")]
    Action {
        /// The effect.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// A trigger that cannot be tested.
    #[error("trigger `{name}`: {reason}")]
    Trigger {
        /// The trigger.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// A profile type needs exactly one profile without a parent: its default values.
    #[error("profile type `{name}` has {roots} profiles without a parent, it needs one")]
    Roots {
        /// The profile type.
        name: String,
        /// How many profiles without a parent it has.
        roots: usize,
    },
    /// Limits, speed or starting value that cannot hold together.
    #[error("`{name}`: {reason}")]
    Bounds {
        /// The property, or the profile and its property.
        name: String,
        /// What is wrong.
        reason: &'static str,
    },
}

/// The limits and pace of a property, for one profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The lowest value.
    pub min: Value,
    /// The highest value.
    pub max: Value,
    /// The most a value moves in a day.
    pub speed: Value,
}

/// A catalogue that passed every check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    properties: BTreeMap<Id<Property>, Property>,
    tags: BTreeMap<Id<Tag>, Tag>,
    types: BTreeMap<Id<ProfileType>, ProfileType>,
    families: BTreeMap<Id<ProfileFamily>, ProfileFamily>,
    profiles: BTreeMap<Id<Profile>, Profile>,
    effects: BTreeMap<Id<Effect>, Effect>,
    links: BTreeMap<Id<Link>, Link>,
    triggers: BTreeMap<Id<Trigger>, Trigger>,
    rules: Option<Rules>,
    // Read once per value and per day: not worth a walk through every link each time.
    changing: BTreeMap<Id<Property>, Vec<Link>>,
    replacing_copy: BTreeSet<Id<Property>>,
    concerned: BTreeSet<(Id<Profile>, Id<Property>)>,
    // Whether any effect reaches others than what has it.
    reaching: bool,
}

/// The rows of a catalogue, not checked yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rows {
    /// The properties.
    pub properties: Vec<Property>,
    /// The tags.
    pub tags: Vec<Tag>,
    /// The profile types.
    pub types: Vec<ProfileType>,
    /// The profile families.
    pub families: Vec<ProfileFamily>,
    /// The profiles.
    pub profiles: Vec<Profile>,
    /// The effects.
    pub effects: Vec<Effect>,
    /// The links.
    pub links: Vec<Link>,
    /// The triggers.
    pub triggers: Vec<Trigger>,
    /// The world settings. Without them nothing moves, so links are refused.
    pub rules: Option<Rules>,
}

fn table<T>(
    rows: Vec<T>,
    table: &'static str,
    key: impl Fn(&T) -> (Id<T>, &str),
) -> Result<BTreeMap<Id<T>, T>, CatalogError> {
    let mut names = BTreeSet::new();
    let mut map = BTreeMap::new();
    for row in rows {
        let (id, name) = key(&row);
        let name = name.to_owned();
        if !names.insert(name.clone()) || map.insert(id, row).is_some() {
            return Err(CatalogError::Twice { table, name });
        }
    }
    Ok(map)
}

impl Catalog {
    /// Checks the rows and makes a catalogue of them.
    pub fn new(rows: Rows) -> Result<Self, CatalogError> {
        let mut catalog = Self {
            properties: table(rows.properties, "property", |row| (row.id, &row.name))?,
            tags: table(rows.tags, "tag", |row| (row.id, &row.name))?,
            types: table(rows.types, "profile type", |row| (row.id, &row.name))?,
            families: table(rows.families, "profile family", |row| (row.id, &row.name))?,
            profiles: table(rows.profiles, "profile", |row| (row.id, &row.name))?,
            effects: table(rows.effects, "effect", |row| (row.id, &row.name))?,
            links: table(rows.links, "link", |row| (row.id, &row.name))?,
            triggers: table(rows.triggers, "trigger", |row| (row.id, &row.name))?,
            rules: rows.rules,
            changing: BTreeMap::new(),
            replacing_copy: BTreeSet::new(),
            concerned: BTreeSet::new(),
            reaching: false,
        };
        let mut effects = catalog.effects.values();
        catalog.reaching = effects.any(|effect| effect.reach != Reach::Itself);
        // Before the checks, which ask it.
        for &profile in catalog.profiles.keys() {
            let properties = catalog.properties.keys().copied();
            let pairs = properties.filter(|&property| catalog.listed(profile, property));
            let pairs: Vec<_> = pairs.map(|property| (profile, property)).collect();
            catalog.concerned.extend(pairs);
        }
        catalog.check_properties()?;
        catalog.check_references()?;
        catalog.check_trees()?;
        catalog.check_values()?;
        catalog.check_effects()?;
        catalog.check_links()?;
        catalog.check_triggers()?;
        catalog.check_rooms()?;
        for link in catalog.links.values() {
            let into = catalog.changing.entry(link.changed_property_id);
            into.or_default().push(link.clone());
            let copies = link.scope == Scope::Contents
                && link.intensity_property_id == link.changed_property_id;
            if link.replaces_copy && copies {
                catalog.replacing_copy.insert(link.changed_property_id);
            }
        }
        Ok(catalog)
    }

    /// The properties, by identifier.
    pub fn properties(&self) -> impl Iterator<Item = &Property> {
        self.properties.values()
    }

    /// The tags, by identifier.
    pub fn tags(&self) -> impl Iterator<Item = &Tag> {
        self.tags.values()
    }

    /// The profile types, by identifier.
    pub fn types(&self) -> impl Iterator<Item = &ProfileType> {
        self.types.values()
    }

    /// The profile families, by identifier.
    pub fn families(&self) -> impl Iterator<Item = &ProfileFamily> {
        self.families.values()
    }

    /// The profiles, by identifier.
    pub fn profiles(&self) -> impl Iterator<Item = &Profile> {
        self.profiles.values()
    }

    /// The effects, by identifier.
    pub fn effects(&self) -> impl Iterator<Item = &Effect> {
        self.effects.values()
    }

    /// The effect with that identifier.
    pub fn effect(&self, id: Id<Effect>) -> Option<&Effect> {
        self.effects.get(&id)
    }

    // Spares the walk up the places when no effect reaches anyone else.
    pub(crate) fn reaches_others(&self) -> bool {
        self.reaching
    }

    /// The links, by identifier.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.links.values()
    }

    /// The links that push a property, by identifier.
    pub fn links_changing(&self, property: Id<Property>) -> impl Iterator<Item = &Link> {
        self.changing.get(&property).into_iter().flatten()
    }

    /// Whether a link brings a property from where one lives, which then is not copied.
    pub fn replaces_copy(&self, property: Id<Property>) -> bool {
        self.replacing_copy.contains(&property)
    }

    /// The triggers, by identifier.
    pub fn triggers(&self) -> impl Iterator<Item = &Trigger> {
        self.triggers.values()
    }

    /// The trigger with that identifier.
    pub fn trigger(&self, id: Id<Trigger>) -> Option<&Trigger> {
        self.triggers.get(&id)
    }

    /// The settings of the world, if the content gives them.
    pub fn rules(&self) -> Option<&Rules> {
        self.rules.as_ref()
    }

    /// The lowest and the highest a bar goes in this world.
    pub fn bar_bounds(&self) -> (Value, Value) {
        let [lowest, highest] = self
            .rules()
            .map_or_else(Rules::default_bar, |rules| rules.bar);
        (lowest, highest)
    }

    /// The property with that identifier.
    pub fn property(&self, id: Id<Property>) -> Option<&Property> {
        self.properties.get(&id)
    }

    /// The tag with that identifier.
    pub fn tag(&self, id: Id<Tag>) -> Option<&Tag> {
        self.tags.get(&id)
    }

    /// The profile type with that identifier.
    pub fn profile_type(&self, id: Id<ProfileType>) -> Option<&ProfileType> {
        self.types.get(&id)
    }

    /// The profile with that identifier.
    pub fn profile(&self, id: Id<Profile>) -> Option<&Profile> {
        self.profiles.get(&id)
    }

    /// Whether the property exists for entities born from that profile: the list of its type,
    /// then what it and its parents add or take away, the nearest one having the last word.
    pub fn concerns(&self, profile: Id<Profile>, property: Id<Property>) -> bool {
        self.concerned.contains(&(profile, property))
    }

    // A room is born from a place that holds no room of its own.
    fn check_rooms(&self) -> Result<(), CatalogError> {
        let tag = self.rules.as_ref().and_then(|rules| rules.place_tag_id);
        if tag.is_some_and(|tag| !self.tags.contains_key(&tag)) {
            return Err(CatalogError::Rules("the tag of a place is a tag"));
        }
        for profile in self.profiles.values() {
            let mut names = BTreeSet::new();
            for room in &profile.rooms {
                if !names.insert(&room.name) {
                    return Err(CatalogError::Room(profile.name.clone()));
                }
                let mut lineage = self.lineage(room.profile_id).peekable();
                if lineage.peek().is_none() {
                    return Err(CatalogError::Unknown {
                        name: profile.name.clone(),
                        table: "profile",
                    });
                }
                if lineage.any(|row| !row.rooms.is_empty()) {
                    return Err(CatalogError::Room(profile.name.clone()));
                }
                // What a profile gives or takes: the nearest of the lineage says it.
                let said = tag.map(|tag| {
                    self.lineage(room.profile_id)
                        .flat_map(|row| &row.tags)
                        .find(|found| found.tag_id == tag)
                        .is_some_and(|found| found.gesture == Gesture::Gives)
                });
                if said == Some(false) {
                    return Err(CatalogError::Room(profile.name.clone()));
                }
            }
        }
        Ok(())
    }

    fn listed(&self, profile: Id<Profile>, property: Id<Property>) -> bool {
        let listed = self
            .profile(profile)
            .and_then(|profile| self.profile_type(profile.type_id))
            .is_some_and(|kind| kind.properties.contains(&property));
        // Bounded: this is asked while the parents are still being checked for loops.
        let mut lineage = self.lineage(profile).take(self.profiles.len());
        let said = lineage.find_map(|profile| profile.values.get(&property)?.has);
        said.unwrap_or(listed)
    }

    /// A profile, then its parent, up to the root of its type.
    pub fn lineage(&self, id: Id<Profile>) -> impl Iterator<Item = &Profile> {
        std::iter::successors(self.profile(id), |profile| {
            profile.parent_id.and_then(|parent| self.profile(parent))
        })
    }

    /// The limits of a property for an entity born from that profile: each one from the
    /// nearest profile of the lineage that sets it, else from the property.
    pub fn limits(&self, profile: Id<Profile>, property: &Property) -> Limits {
        let rules = || {
            self.lineage(profile)
                .filter_map(|profile| profile.values.get(&property.id))
        };
        Limits {
            min: rules()
                .find_map(|rule| rule.min)
                .unwrap_or(property.default_min),
            max: rules()
                .find_map(|rule| rule.max)
                .unwrap_or(property.default_max),
            speed: rules()
                .find_map(|rule| rule.speed)
                .unwrap_or(property.default_speed),
        }
    }

    fn check_properties(&self) -> Result<(), CatalogError> {
        for property in self.properties.values() {
            let refuse = |reason| {
                Err(CatalogError::Bounds {
                    name: property.name.clone(),
                    reason,
                })
            };
            if property.default_min > property.default_max {
                return refuse("the minimum is above the maximum");
            }
            let paced = [property.pacing.rise, property.pacing.fall];
            for of in paced.into_iter().flatten() {
                if property.kind == PropertyKind::Number {
                    return refuse("only the speed of a bar follows a property");
                }
                if !self.properties.contains_key(&of.property_id) {
                    return refuse("what changes its speed is not a property");
                }
            }
            if property.default_speed < Value::ZERO {
                return refuse("a speed cannot be negative");
            }
            if property.reference <= Value::ZERO {
                return refuse("the reference must be above zero");
            }
            if property.kind == PropertyKind::Number && property.default_min < Value::ZERO {
                return refuse("a number starts at zero or above");
            }
            let bar = self.bar_bounds();
            let outside = |value| value < bar.0 || value > bar.1;
            let ends = [property.default_min, property.default_max];
            if property.kind != PropertyKind::Number && ends.into_iter().any(outside) {
                return refuse("a bar stays within the bounds of bars");
            }
        }
        Ok(())
    }

    fn check_references(&self) -> Result<(), CatalogError> {
        let unknown = |name: &str, table| {
            Err(CatalogError::Unknown {
                name: name.to_owned(),
                table,
            })
        };
        for kind in self.types.values() {
            if !kind
                .properties
                .iter()
                .all(|id| self.properties.contains_key(id))
            {
                return unknown(&kind.name, "property");
            }
        }
        for family in self.families.values() {
            if !self.types.contains_key(&family.type_id) {
                return unknown(&family.name, "profile type");
            }
        }
        for profile in self.profiles.values() {
            if !self.types.contains_key(&profile.type_id) {
                return unknown(&profile.name, "profile type");
            }
            if let Some(family) = profile.family_id {
                match self.families.get(&family) {
                    None => return unknown(&profile.name, "profile family"),
                    Some(family) if family.type_id != profile.type_id => {
                        return Err(CatalogError::OtherType(profile.name.clone()));
                    }
                    Some(_) => {}
                }
            }
            if let Some(parent) = profile.parent_id {
                match self.profiles.get(&parent) {
                    None => return unknown(&profile.name, "profile"),
                    Some(parent) if parent.type_id != profile.type_id => {
                        return Err(CatalogError::OtherType(profile.name.clone()));
                    }
                    Some(_) => {}
                }
            }
            if !profile
                .values
                .keys()
                .all(|id| self.properties.contains_key(id))
            {
                return unknown(&profile.name, "property");
            }
            // Taking a property away is the one thing to say about a property one lacks.
            let takes_away = PropertyRule {
                has: Some(false),
                ..PropertyRule::default()
            };
            let mut said = profile.values.iter();
            let misplaced =
                said.find(|&(&id, rule)| *rule != takes_away && !self.concerns(profile.id, id));
            if let Some((&id, _)) = misplaced {
                return Err(CatalogError::NotOfType {
                    profile: profile.name.clone(),
                    property: self.properties[&id].name.clone(),
                });
            }
            let mut tags = BTreeSet::new();
            for tag in &profile.tags {
                if !self.tags.contains_key(&tag.tag_id) {
                    return unknown(&profile.name, "tag");
                }
                if !tags.insert(tag.tag_id) {
                    return Err(CatalogError::Twice {
                        table: "tag of the profile",
                        name: profile.name.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn check_effects(&self) -> Result<(), CatalogError> {
        for effect in self.effects.values() {
            let unknown = |table| CatalogError::Unknown {
                name: effect.name.clone(),
                table,
            };
            if effect.duration == Some(0) {
                return Err(CatalogError::NoTime(effect.name.clone()));
            }
            if !effect.tags.iter().all(|id| self.tags.contains_key(id)) {
                return Err(unknown("tag"));
            }
            for modifier in &effect.modifiers {
                if let Modifier::Add { amount, .. }
                | Modifier::AddMin { amount, .. }
                | Modifier::AddMax { amount, .. }
                | Modifier::AddSpeed { amount, .. } = *modifier
                    && amount.thousandths().unsigned_abs() > LARGEST_MODIFIER
                {
                    return Err(CatalogError::TooLarge(effect.name.clone()));
                }
                let property = match *modifier {
                    Modifier::Add { property, .. }
                    | Modifier::AddMin { property, .. }
                    | Modifier::AddMax { property, .. }
                    | Modifier::AddSpeed { property, .. }
                    | Modifier::Percent { property, .. }
                    | Modifier::CutProperty { property } => property,
                    Modifier::CutEffect { effect } if self.effects.contains_key(&effect) => {
                        continue;
                    }
                    Modifier::CutEffect { .. } => return Err(unknown("effect")),
                };
                let row = self.properties.get(&property);
                let row = row.ok_or_else(|| unknown("property"))?;
                let percent = matches!(modifier, Modifier::Percent { .. });
                if percent && row.kind != PropertyKind::Number {
                    return Err(CatalogError::PercentOnBar {
                        effect: effect.name.clone(),
                        property: row.name.clone(),
                    });
                }
            }
        }
        for profile in self.profiles.values() {
            if !profile
                .effects
                .iter()
                .all(|id| self.effects.contains_key(id))
            {
                return Err(CatalogError::Unknown {
                    name: profile.name.clone(),
                    table: "effect",
                });
            }
        }
        Ok(())
    }

    fn check_links(&self) -> Result<(), CatalogError> {
        if let Some(rules) = &self.rules {
            let count = rules.levels.len();
            let rising = rules.levels.windows(2).all(|two| two[0] < two[1]);
            let above = rules
                .levels
                .first()
                .is_some_and(|&first| Value::ZERO < first);
            if !(above && rising && count <= MOST_LEVELS) {
                return Err(CatalogError::Rules(
                    "levels must rise from above zero, fifty of them at most",
                ));
            }
            let segments = 2 * count + 1;
            if rules.reactions.len() != segments || rules.day_factors.len() != segments {
                return Err(CatalogError::Rules(
                    "reactions and day_factors take one figure for each segment of a bar",
                ));
            }
            let [lowest, highest] = rules.bar.map(Value::thousandths);
            let holds_zero = lowest <= 0 && 0 < highest;
            if !(holds_zero && lowest >= -WIDEST_BAR && highest <= WIDEST_BAR) {
                return Err(CatalogError::Rules(
                    "a bar goes from zero or less to above zero, within a million points",
                ));
            }
            let farthest = highest.unsigned_abs().max(lowest.unsigned_abs());
            if rules.resistance.thousandths() <= 0
                || rules.resistance.thousandths().unsigned_abs() <= farthest
            {
                return Err(CatalogError::Rules(
                    "the resistance must be past the bounds of a bar",
                ));
            }
            let speed = rules.speed_property_id;
            if speed.is_some_and(|speed| {
                let found = self.properties.get(&speed);
                found.is_none_or(|row| row.kind != PropertyKind::Number)
            }) {
                return Err(CatalogError::Rules("the speed of a trip is a number"));
            }
            let handling = rules.handling;
            let handled = |of: Handling| [of.acceleration, of.front_braking, of.turn];
            let modes = rules.modes.iter().flat_map(|mode| {
                let named = [Some(mode.speed), mode.clear_of];
                named.into_iter().chain(handled(mode.handling))
            });
            let mut named = handled(handling).into_iter().chain(modes).flatten();
            if named.any(|property| {
                let found = self.properties.get(&property);
                found.is_none_or(|row| row.kind != PropertyKind::Number)
            }) {
                return Err(CatalogError::Rules("a traveller handles by numbers"));
            }
            let docking = rules
                .docking
                .map(|it| [it.size_property_id, it.largest_property_id]);
            if docking.into_iter().flatten().any(|property| {
                let found = self.properties.get(&property);
                found.is_none_or(|row| row.kind != PropertyKind::Number)
            }) {
                return Err(CatalogError::Rules("docking compares numbers"));
            }
            let protection = crate::region::protection_properties(rules.protection);
            if protection.into_iter().flatten().any(|property| {
                let found = self.properties.get(&property);
                found.is_none_or(|row| row.kind != PropertyKind::Number)
            }) {
                return Err(CatalogError::Rules("protection counts in numbers"));
            }
            if rules.risk_property_id.is_some_and(|property| {
                let found = self.properties.get(&property);
                found.is_none_or(|row| row.kind != PropertyKind::Number)
            }) {
                return Err(CatalogError::Rules("a risk is a number"));
            }
            if rules.accepted_risk > 100 {
                return Err(CatalogError::Rules("an accepted risk is a percent"));
            }
            if rules.days_per_year == 0 {
                return Err(CatalogError::Rules("a year has a day or more"));
            }
            let pace = |percent| (1..=100).contains(&percent);
            if !(pace(rules.turn_keeps) && pace(rules.slowest)) {
                return Err(CatalogError::Rules("a kept pace goes from 1 to 100 %"));
            }
        }
        if let Some(rules) = &self.rules {
            if rules.fact_years == 0 {
                return Err(CatalogError::Rules("facts are kept for a year or more"));
            }
            if rules.effect_packets == 0 {
                return Err(CatalogError::Rules(
                    "an effect held in part is kept in a packet or more",
                ));
            }
            if !(1..=50).contains(&rules.split_share) {
                return Err(CatalogError::Rules(
                    "a camp that splits a group is from 1 to 50 percent of it",
                ));
            }
            if usize::from(rules.split_segment) >= rules.levels.len() {
                return Err(CatalogError::Rules(
                    "members must be able to be past the split segment",
                ));
            }
            if rules.tally_days == 0 {
                return Err(CatalogError::Rules(
                    "a fact of a group covers a day or more",
                ));
            }
            let [calmest, riskiest] = rules.risk_ratio;
            if calmest == 0 || calmest > 100 || riskiest < 100 {
                return Err(CatalogError::Rules("the bounds on a risk hold 100 %"));
            }
            let [least, most] = rules.days_ratio;
            // Past a hundred times its push, sums of pushes could overflow.
            if rules.most_lasting > 10_000 {
                return Err(CatalogError::Rules(
                    "a push gets at most a hundred times worse",
                ));
            }
            if rules.revive > 100 {
                return Err(CatalogError::Rules("a woken share goes up to 100 %"));
            }
            if !(1..=100).contains(&least) || most < 100 {
                return Err(CatalogError::Rules("the bounds on days hold 100 %"));
            }
            let [least, most] = rules.speed_ratio;
            if !(1..=100).contains(&least) || most < 100 {
                return Err(CatalogError::Rules("the bounds on speeds hold 100 %"));
            }
            let curve = &rules.crowd_curve;
            let rising = curve.windows(2).all(|two| {
                let ([people, felt], [more, heavier]) = (two[0], two[1]);
                people < more && felt <= heavier
            });
            let sound = curve.first() == Some(&[1, 1])
                && curve.len() <= MOST_LEVELS
                && curve.iter().all(|[people, felt]| felt <= people);
            if !(sound && rising) {
                return Err(CatalogError::Rules(
                    "crowd_curve rises from [1, 1], and no crowd weighs more than its people",
                ));
            }
            if let Some(habit) = rules.crowd_habit_property_id
                && self
                    .properties
                    .get(&habit)
                    .is_none_or(|row| row.kind != PropertyKind::Number)
            {
                return Err(CatalogError::Rules("crowd_habit names a number"));
            }
            if rules.day_factors.contains(&0) {
                return Err(CatalogError::Rules("a factor on days is above 0 %"));
            }
        }
        for link in self.links.values() {
            let Some(rules) = &self.rules else {
                return Err(CatalogError::Rules("links need the rules of the world"));
            };
            let properties = [
                Some(link.intensity_property_id),
                link.sensitivity_property_id,
                Some(link.changed_property_id),
                link.place_property_id,
            ];
            let mut named = properties.into_iter().flatten();
            if !named.all(|id| self.properties.contains_key(&id)) {
                return Err(CatalogError::Unknown {
                    name: link.name.clone(),
                    table: "property",
                });
            }
            let refuse = |reason| {
                Err(CatalogError::Link {
                    name: link.name.clone(),
                    reason,
                })
            };
            if link.coefficient.thousandths().unsigned_abs() > LARGEST_MODIFIER {
                return refuse("this coefficient is too large");
            }
            let copy = link.scope == Scope::Contents
                && link.intensity_property_id == link.changed_property_id;
            if let Some(wear) = &link.wear {
                if wear.days == 0 || wear.recover_days == 0 {
                    return refuse("getting used to a push and forgetting it take a day or more");
                }
                if wear.lasting > rules.most_lasting {
                    return refuse("it gets worse than the rules of the world allow");
                }
                if wear.theme.as_deref() == Some("") {
                    return refuse("a theme has a name");
                }
                let of = wear.days_property_id;
                if of.is_some_and(|(property, _)| !self.properties.contains_key(&property)) {
                    return Err(CatalogError::Unknown {
                        name: link.name.clone(),
                        table: "property",
                    });
                }
            }
            if let Some(place) = link.place_property_id {
                if link.scope != Scope::Contacts {
                    return refuse("only a link between contacts counts where they are");
                }
                if self.properties[&place].kind != PropertyKind::Number {
                    return refuse("what a place counts for is a number");
                }
            }
            if link.here && (link.scope != Scope::Contents || link.replaces_copy) {
                return refuse(
                    "only a link from the contents, copying nothing, reads where one is",
                );
            }
            if link.replaces_copy && !copy {
                return refuse("only a link to the same property of the contents replaces a copy");
            }
        }
        Ok(())
    }

    // Everything a trigger or an action names exists.
    fn check_triggers(&self) -> Result<(), CatalogError> {
        for trigger in self.triggers.values() {
            let refuse = |reason| {
                Err(CatalogError::Trigger {
                    name: trigger.name.clone(),
                    reason,
                })
            };
            if trigger.conditions.is_empty() {
                return refuse("it has no condition");
            }
            if trigger.chance > 10_000 {
                return refuse("a chance cannot pass 100 %");
            }
            for condition in &trigger.conditions {
                if condition.on == Target::Present {
                    return refuse("a condition is on the actor or its place");
                }
                if let Some(share) = condition.share {
                    let value = !matches!(condition.test, Test::Has { .. } | Test::Lacks { .. });
                    if !(1..=100).contains(&share) || !value || condition.on != Target::Actor {
                        return refuse("a share, of 1 to 100 %, is of a value of the actor");
                    }
                }
                if let Test::Risk {
                    from,
                    to,
                    most,
                    curve,
                    with,
                    ..
                } = condition.test
                {
                    if from == to || most > 10_000 || !(1..=3).contains(&curve) {
                        return refuse(
                            "a risk goes from one value to another, up to 100 %, on a curve of 1 to 3",
                        );
                    }
                    let number = |id| {
                        let property = self.properties.get(&id);
                        property.is_some_and(|property| property.kind == PropertyKind::Number)
                    };
                    if with.is_some_and(|(of, _)| !number(of)) {
                        return refuse("a risk is swayed by a number");
                    }
                }
                let found = match condition.test {
                    Test::AtLeast { property, .. }
                    | Test::AtMost { property, .. }
                    | Test::Risk { property, .. } => self.properties.contains_key(&property),
                    Test::Has { tag } | Test::Lacks { tag } => self.tags.contains_key(&tag),
                };
                if !found {
                    return refuse("a condition names something unknown");
                }
            }
        }
        for profile in self.profiles.values() {
            if profile
                .trigger_id
                .is_some_and(|id| !self.triggers.contains_key(&id))
            {
                return Err(CatalogError::Unknown {
                    name: profile.name.clone(),
                    table: "trigger",
                });
            }
        }
        for effect in self.effects.values() {
            for action in &effect.actions {
                if let Some(wear) = action.wears {
                    let followed = matches!(action.deed, Deed::Change { .. })
                        && wear.times > 0
                        && wear.lasting <= 100
                        && wear.recover_days > 0
                        && wear
                            .days_property_id
                            .is_none_or(|(of, _)| self.properties.contains_key(&of));
                    if !followed {
                        return Err(CatalogError::Action {
                            name: effect.name.clone(),
                            reason: "only a change is got used to: after a time or more, up to 100 % \
                                     left, forgotten over a day or more",
                        });
                    }
                }
                let deed = match action.deed {
                    Deed::Change { property, .. } => self.properties.contains_key(&property),
                    Deed::AddTag { tag } | Deed::RemoveTag { tag } => self.tags.contains_key(&tag),
                    Deed::PutEffect { effect } | Deed::RemoveEffect { effect } => {
                        self.effects.contains_key(&effect)
                    }
                    Deed::AddProfile { profile, .. } | Deed::RemoveProfile { profile } => {
                        self.profiles.contains_key(&profile)
                    }
                };
                if let Deed::AddProfile { degree, .. } = action.deed
                    && degree > 100
                {
                    return Err(CatalogError::Degree(effect.name.clone()));
                }
                let tag = action
                    .with_tag
                    .is_none_or(|tag| self.tags.contains_key(&tag));
                if !(deed && tag) {
                    return Err(CatalogError::Unknown {
                        name: effect.name.clone(),
                        table: "row of an action",
                    });
                }
            }
        }
        Ok(())
    }

    fn check_trees(&self) -> Result<(), CatalogError> {
        for profile in self.profiles.values() {
            let mut ancestors = self.lineage(profile.id).skip(1).take(self.profiles.len());
            if ancestors.any(|ancestor| ancestor.id == profile.id) {
                return Err(CatalogError::ParentLoop(profile.name.clone()));
            }
        }
        for kind in self.types.values() {
            let roots = self
                .profiles
                .values()
                .filter(|profile| profile.type_id == kind.id && profile.parent_id.is_none())
                .count();
            if roots != 1 {
                return Err(CatalogError::Roots {
                    name: kind.name.clone(),
                    roots,
                });
            }
        }
        Ok(())
    }

    fn check_values(&self) -> Result<(), CatalogError> {
        for profile in self.profiles.values() {
            let properties = self.properties.values();
            for property in properties.filter(|p| self.concerns(profile.id, p.id)) {
                let limits = self.limits(profile.id, property);
                // Inherited too: a child that narrows the limits may leave a parent's value outside.
                let base = self
                    .lineage(profile.id)
                    .find_map(|profile| profile.values.get(&property.id)?.base);
                let is_bar = property.kind != PropertyKind::Number;
                let reason = if limits.min > limits.max {
                    "the minimum is above the maximum"
                } else if limits.speed < Value::ZERO {
                    "a speed cannot be negative"
                } else if !is_bar && limits.min < Value::ZERO {
                    "a number starts at zero or above"
                } else if is_bar
                    && (limits.min < self.bar_bounds().0 || limits.max > self.bar_bounds().1)
                {
                    "a bar stays within the bounds of bars"
                } else if base.is_some_and(|base| base < limits.min || base > limits.max) {
                    "the starting value is outside its limits"
                } else {
                    continue;
                };
                return Err(CatalogError::Bounds {
                    name: format!("{}, {}", profile.name, property.name),
                    reason,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
