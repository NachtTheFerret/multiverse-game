//! The shape of a content file. An unknown field is refused, so a typo cannot pass unseen.

use std::collections::BTreeMap;

use serde::Deserialize;
use sim::catalog::records::{
    Carrier, Gesture, More, PropertyKind, Reach, Response, Rules, Scope, Stretch, TagMode, Target,
    Visibility, Worsens,
};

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
    /// The `[[effect]]` tables.
    pub effect: Vec<EffectEntry>,
    /// The `[[link]]` tables.
    pub link: Vec<LinkEntry>,
    /// The `[[trigger]]` tables.
    pub trigger: Vec<TriggerEntry>,
    /// The `[rules]` table, written once.
    pub rules: Option<RulesEntry>,
    /// The `[[entity]]` tables: what a new world starts with.
    pub entity: Vec<EntityEntry>,
    /// The `[[way]]` tables: the ways a new world starts with.
    pub way: Vec<WayEntry>,
    /// The `[[zone]]` tables: the zones a new world starts with.
    pub zone: Vec<ZoneEntry>,
    /// The `[[system]]` tables. Without any, the world is one system.
    pub system: Vec<SystemEntry>,
    /// The `[[passage]]` tables: the passages between systems a new world starts with.
    pub passage: Vec<PassageEntry>,
    /// The `[[means]]` tables: the means of crossing with no passage.
    pub means: Vec<MeansEntry>,
    /// The `[transit]` table: what crossings read on a traveller.
    pub transit: Option<TransitEntry>,
    /// The `[[end]]` tables: whose a gate is.
    pub end: Vec<EndEntry>,
    /// Whether two files gave `[transit]`.
    #[serde(skip)]
    pub more_transits: bool,
    /// Whether two files gave `[rules]`.
    #[serde(skip)]
    pub more_rules: bool,
}

impl File {
    /// Adds the rows of another file.
    pub fn append(&mut self, mut other: Self) {
        self.property.append(&mut other.property);
        self.tag.append(&mut other.tag);
        self.profile_type.append(&mut other.profile_type);
        self.profile_family.append(&mut other.profile_family);
        self.profile.append(&mut other.profile);
        self.effect.append(&mut other.effect);
        self.link.append(&mut other.link);
        self.trigger.append(&mut other.trigger);
        // Two files that both give them would leave one unread: the compiler refuses it.
        self.more_rules |= other.more_rules || (self.rules.is_some() && other.rules.is_some());
        self.rules = other.rules.or(self.rules.take());
        self.entity.append(&mut other.entity);
        self.way.append(&mut other.way);
        self.zone.append(&mut other.zone);
        self.system.append(&mut other.system);
        self.passage.append(&mut other.passage);
        self.means.append(&mut other.means);
        self.end.append(&mut other.end);
        self.more_transits |=
            other.more_transits || (self.transit.is_some() && other.transit.is_some());
        self.transit = other.transit.or(self.transit.take());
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
    /// What changes its speed as it leaves zero. Bars only.
    #[serde(default)]
    pub rise_pace: Option<PaceEntry>,
    /// What changes its speed as it comes back. Bars only.
    #[serde(default)]
    pub fall_pace: Option<PaceEntry>,
    /// Whether two camps on it split a group. Bars only.
    #[serde(default)]
    pub splits_groups: bool,
}

/// What changes the speed of a bar.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaceEntry {
    /// The name of a property of the entity whose bar moves.
    pub property: String,
    /// `faster` or `slower`: what more of that property does to the speed.
    pub more: More,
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
    /// Whether the profile gives the property, or takes it away.
    pub has: Option<bool>,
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
    /// The names of its effects.
    #[serde(default)]
    pub effects: Vec<String>,
    /// For an act: the trigger that makes it happen.
    pub trigger: Option<String>,
    /// For an act: whether it is aimed at someone.
    #[serde(default)]
    pub aims: bool,
    /// For an act: whether each of its facts is kept for ever.
    #[serde(default)]
    pub kept: bool,
    /// The places born inside whoever is born from it.
    #[serde(default)]
    pub rooms: Vec<RoomEntry>,
}

/// The numbers of `docking`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockingEntry {
    /// The name of the number that says how large a traveller is.
    pub size: String,
    /// The name of the number of a place that says the largest it takes.
    pub largest: String,
}

/// The numbers of `protection`, each by the name of its property.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectionEntry {
    /// The hull a ship has when whole.
    pub hull: Option<String>,
    /// The most its shield holds.
    pub shield: Option<String>,
    /// The points its shield gets back in a day.
    pub recharge: Option<String>,
    /// The seconds of game time its shield takes to come up again.
    pub raise: Option<String>,
    /// Above zero, its shield stays up in the modes that lower shields.
    pub kept: Option<String>,
}

/// How captains draw their ways.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaysEntry {
    /// The least and the most room kept around what lets no one through, in percent.
    pub margin: [u16; 2],
    /// What each point of size adds to it.
    #[serde(default)]
    pub margin_per_size: u16,
    /// The most a way is bowed to a side, in percent of its length.
    #[serde(default)]
    pub bulge: u8,
    /// How far the sharpest of a bow moves towards one end, in percent.
    #[serde(default)]
    pub skew: u8,
    /// How much longer a way on one side may be and still be taken, in percent.
    #[serde(default)]
    pub side: u8,
    /// The least and the most a line is bent.
    pub sweep: Option<[u16; 2]>,
}

/// The acts of `trip_acts`, each by the name of its profile.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TripActsEntry {
    /// Noted of whoever gets where they set out for.
    pub arrived: Option<String>,
    /// Noted of whoever finds no way through the zones.
    pub no_way: Option<String>,
    /// Noted of whoever finds a door shut to them.
    pub shut: Option<String>,
    /// Noted of a ship harmed in a dangerous zone.
    pub harmed: Option<String>,
    /// Noted of a ship that breaks down.
    pub broken: Option<String>,
}

/// A place inside what a profile gives birth to.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomEntry {
    /// Its name within its holder.
    pub name: String,
    /// The name of the profile it is born from.
    pub profile: String,
}

/// An effect. Amounts are whole points and whole percents, by property name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectEntry {
    /// The name shown.
    pub name: String,
    /// The family it cannot add up within.
    pub family: Option<String>,
    /// Which one of a family stays.
    #[serde(default)]
    pub strength: u16,
    /// How long it lasts, in days of game time.
    pub days: Option<u32>,
    /// Whom it reaches: `self`, those `present` in what has it, or its `residents`.
    #[serde(default)]
    pub reaches: Reach,
    /// `all` or `any` of the tags.
    #[serde(default)]
    pub needs: TagMode,
    /// The tags it needs.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Points added.
    #[serde(default)]
    pub add: BTreeMap<String, i64>,
    /// Percentages added.
    #[serde(default)]
    pub percent: BTreeMap<String, i32>,
    /// Points moving the lowest value.
    #[serde(default)]
    pub add_min: BTreeMap<String, i64>,
    /// Points moving the highest value.
    #[serde(default)]
    pub add_max: BTreeMap<String, i64>,
    /// Points added to the daily pace.
    #[serde(default)]
    pub add_speed: BTreeMap<String, i64>,
    /// Properties whose other modifiers it cancels.
    #[serde(default)]
    pub cut_values: Vec<String>,
    /// Effects it cancels.
    #[serde(default)]
    pub cut: Vec<String>,
    /// What it does once, when it happens.
    #[serde(default)]
    pub actions: Vec<ActionEntry>,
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
    /// The name of the system it is in; without it, that of what holds it or of what it turns
    /// around, else the first one.
    pub system: Option<String>,
    /// The body it turns around, and how.
    pub orbit: Option<OrbitEntry>,
    /// The name of the place it has set out for when it enters the world.
    pub going: Option<String>,
    /// Whether it was ordered to cross dangerous zones on the way.
    #[serde(default)]
    pub cross: bool,
    /// Whether one passes: `closed`, or `reserved` to `pass_tag`. Open without it.
    pub access: Option<AccessEntry>,
    /// The name of the tag that passes where it is reserved.
    pub pass_tag: Option<String>,
    /// Profiles added to it from the start.
    #[serde(default)]
    pub profiles: Vec<AddedEntry>,
    /// The names of the effects it starts with.
    #[serde(default)]
    pub effects: Vec<String>,
    /// Its own resting values, in whole points, by property name.
    #[serde(default)]
    pub values: BTreeMap<String, i64>,
    /// How many members it stands for, which makes it a group of its profile.
    pub headcount: Option<u32>,
    /// The name of the group it is part of. A group only.
    pub parent: Option<String>,
    /// Its members by temperament: for a bar, how many rest in each segment counted from the
    /// middle one, `-1` below it and `1` above. The others rest in the middle. A group only.
    #[serde(default)]
    pub spread: BTreeMap<String, BTreeMap<String, u32>>,
}

/// Whether a place or a way lets one pass.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessEntry {
    /// Anyone passes.
    Open,
    /// No one does.
    Closed,
    /// Who has the tag does.
    Reserved,
}

/// A zone of space around an entity.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneEntry {
    /// The name of what it is around.
    pub around: String,
    /// From how far of it, in kilometres: a ring.
    #[serde(default)]
    pub inner: u64,
    /// Up to how far, in kilometres.
    pub outer: u64,
    /// The percent of its speed a ship keeps in it; zero lets no one through.
    pub pace: u8,
    /// The chance in percent, for a day spent in it, that harm is done.
    #[serde(default)]
    pub danger: u8,
    /// The name of the effect put on the ship and those aboard when it is.
    pub effect: Option<String>,
    /// The number of a ship that takes that much percent off the slowing and the danger.
    pub eased_by: Option<String>,
    /// The mean size of the rocks, for a field of them, counted as the size of ships is.
    #[serde(default)]
    pub rock: u32,
    /// What it does instead to a ship smaller than the rock that strikes it.
    pub crush: Option<String>,
    /// The points a shock takes from a shield and hull, by a rock of the mean size in a field.
    #[serde(default)]
    pub damage: u32,
    /// Days after the birth of the world when it first is there.
    #[serde(default)]
    pub starts: u64,
    /// Days it stays each time; for good without it.
    pub lasts: Option<u64>,
    /// Days from one start to the next.
    pub every: Option<u64>,
}

/// A way between two places.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WayEntry {
    /// The names of the places it joins.
    pub between: [String; 2],
    /// How long it is, in metres; without it, the straight line.
    pub metres: Option<u64>,
    /// How long it takes whatever the speed, in seconds.
    pub seconds: Option<u64>,
    /// Whether one passes, as for a place.
    pub access: Option<AccessEntry>,
    /// The tag that passes where it is reserved.
    pub pass_tag: Option<String>,
    /// How many it lets in at a time; all who come without it.
    pub at_once: Option<u32>,
    /// The seconds from one time it lets in to the next.
    pub interval: Option<u64>,
    /// The chance in percent that taking it does harm.
    #[serde(default)]
    pub chance: u8,
    /// The effect then put on the traveller and all aboard.
    pub effect: Option<String>,
}

/// A system. New ones go last: the order numbers them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemEntry {
    /// The name, which names it within the content.
    pub name: String,
    /// Where it is in the plane of the galaxy, in thousandths of a light-year.
    #[serde(default)]
    pub x: i64,
    /// The same, a quarter of a turn from `x`.
    #[serde(default)]
    pub y: i64,
}

/// A passage between two places of two systems.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageEntry {
    /// The names of the places it joins.
    pub between: [String; 2],
    /// How long it takes, in seconds.
    pub seconds: u64,
    /// Whether one passes, as for a place.
    pub access: Option<AccessEntry>,
    /// The tag that passes where it is reserved.
    pub pass_tag: Option<String>,
    /// For one that comes and goes, the day it is first there.
    pub starts: Option<u64>,
    /// How many days it stays each time.
    pub lasts: Option<u64>,
    /// How many days from one time it comes to the next.
    pub every: Option<u64>,
    /// How many it lets in at a time; all who come without it.
    pub at_once: Option<u32>,
    /// The seconds from one time it lets in to the next.
    pub interval: Option<u64>,
    /// Nothing smaller enters, by the number `[transit]` names as the size.
    pub smallest: Option<i64>,
    /// Nothing larger enters.
    pub largest: Option<i64>,
    /// What lets a traveller take it, one being enough; all pass without it.
    #[serde(default)]
    pub accepts: Vec<AcceptedEntry>,
    /// For one that throws out who is inside when it shuts: how far off the way, at most, in
    /// kilometres.
    pub collapses: Option<u64>,
    /// The chance in percent that crossing it does harm.
    #[serde(default)]
    pub chance: u8,
    /// The effect then put on the traveller and all aboard.
    pub effect: Option<String>,
}

/// One thing a passage accepts: a number at least that high, or a tag.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptedEntry {
    /// The name of a number of the traveller.
    pub property: Option<String>,
    /// The least of that number; any above zero without it.
    pub at_least: Option<i64>,
    /// The name of a tag of the traveller.
    pub tag: Option<String>,
}

/// A means of crossing that needs no passage.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeansEntry {
    /// The name it is asked by.
    pub name: String,
    /// The number of the traveller that says how far it reaches, in light-years.
    pub range: Option<String>,
    /// The number of the traveller that says how much it can take.
    pub load: Option<String>,
    /// How long it takes whatever the distance; without it, the distance at the speed of the
    /// traveller.
    pub seconds: Option<u64>,
    /// The tag that lets its bearer pass closed places by this means.
    pub through: Option<String>,
}

/// What crossings read on a traveller.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitEntry {
    /// The number that says how large it is.
    pub size: Option<String>,
    /// The number that says how long it accepts to wait, in hours.
    pub patience: Option<String>,
    /// The hours one without that number accepts to wait; for ever without it.
    pub usual_patience: Option<u64>,
}

/// Whose a gate is.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndEntry {
    /// The name of the place that is the gate.
    pub place: String,
    /// The name of its owner.
    pub owner: Option<String>,
    /// Those with this tag are let in before the others.
    pub first: Option<String>,
}

/// How an entity turns around another one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitEntry {
    /// The name of what it turns around.
    pub around: String,
    /// How far from it, in kilometres.
    pub distance: u64,
    /// Days for one turn; without it, it stays where it is.
    #[serde(default)]
    pub days: u64,
    /// Where it was when the world was born, in degrees.
    #[serde(default)]
    pub angle: u16,
}

/// A link. The coefficient is in whole points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkEntry {
    /// The name shown.
    pub name: String,
    /// The property of the source.
    pub from: String,
    /// The property pushed.
    pub to: String,
    /// The property that makes the pushed entity react more or less.
    pub sensitivity: Option<String>,
    /// The points for one level.
    pub coefficient: i64,
    /// `self`, `contents`, `contacts` or `container`.
    pub scope: Scope,
    /// Whether the pushed entity stops copying this value from where it lives.
    #[serde(default)]
    pub replaces_copy: bool,
    /// With `contents`: read from where the entity is rather than where it lives.
    #[serde(default)]
    pub here: bool,
    /// With `contacts`: the number of the place that says how much of the push is felt there.
    pub place: Option<String>,
    /// `steps` (the default) or `gradual`: how a bar it reads weighs.
    #[serde(default)]
    pub response: Response,
    /// Days to get used to the push; without it the push never changes.
    pub days: Option<u32>,
    /// What is left of the push in the long run, in percent: 100 unless said.
    pub lasting: Option<u16>,
    /// Days to forget it: `days` unless said.
    pub recover_days: Option<u32>,
    /// What it shares with the pushes it wakes.
    pub theme: Option<String>,
    /// Which pushes get worse: `up`, `down` or `both`. Needed when `lasting` is over 100.
    pub worsens: Option<Worsens>,
    /// The property of the pushed entity that changes `days`.
    pub days_property: Option<String>,
    /// Which way it changes them: `shorter` or `longer`.
    pub days_with: Option<Stretch>,
}

/// A further way of moving through space; its keys name numbers, as those of `[rules]` do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeEntry {
    /// How fast, in kilometres an hour. A traveller without it cannot move this way.
    pub speed: String,
    /// How fast it speeds up this way.
    pub acceleration: Option<String>,
    /// What its front thrusters stop it with.
    pub front_braking: Option<String>,
    /// The seconds it takes to turn round.
    pub turn: Option<String>,
    /// The number of a body saying how far off it, in kilometres, this way cannot be used.
    pub clear_of: Option<String>,
    /// What the danger of zones is multiplied by in it; 1 without it.
    pub danger: Option<u8>,
    /// Whether shields are down in it.
    #[serde(default)]
    pub lowers_shields: bool,
}

/// The settings of the whole world, in whole points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesEntry {
    /// The name of the number that says how fast something travels, in kilometres an hour.
    pub speed: Option<String>,
    /// The numbers that keep what is too large from setting out for a place.
    pub docking: Option<DockingEntry>,
    /// The numbers of a ship that shocks are taken on.
    pub protection: Option<ProtectionEntry>,
    /// The acts noted of those who travel.
    pub trip_acts: Option<TripActsEntry>,
    /// How captains draw their ways, each their own.
    pub ways: Option<WaysEntry>,
    /// The name of the tag of a place: one is put only in what has it.
    pub place: Option<String>,
    /// The name of the number that says how fast it speeds up, in metres a second each second.
    /// Without it, it is at its speed at once.
    pub acceleration: Option<String>,
    /// The same for what its front thrusters stop it with. Without them, it turns round.
    pub front_braking: Option<String>,
    /// The name of the number that says how many seconds it takes to turn round.
    pub turn: Option<String>,
    /// Further ways of moving, taken where they are quicker.
    #[serde(default)]
    pub modes: Vec<ModeEntry>,
    /// The chance of harm in a day, in percent, a ship takes without being ordered to.
    #[serde(default = "Rules::default_accepted_risk")]
    pub accepted_risk: u8,
    /// The number of a ship that says the risk it accepts itself.
    pub risk: Option<String>,
    /// The lowest and the highest a bar goes.
    #[serde(default = "bar")]
    pub bar: [i64; 2],
    /// Where each level of a bar starts, on either side of zero.
    pub levels: Vec<i64>,
    /// Days in one year of game time.
    #[serde(default = "Rules::default_days_per_year")]
    pub days_per_year: u16,
    /// How hard it is to move a bar away from zero.
    pub resistance: i64,
    /// The reaction of each segment of a bar, lowest level first, zero in the middle, in
    /// percent.
    pub reactions: Vec<i32>,
    /// The most a source weighs.
    pub max_intensity: u8,
    /// The most a number makes one react.
    pub max_sensitivity: u8,
    /// The pace, in percent, kept at each close turn back.
    #[serde(default = "turn_keeps")]
    pub turn_keeps: u8,
    /// The least pace, in percent.
    #[serde(default = "slowest")]
    pub slowest: u8,
    /// Calm days that give the pace back.
    #[serde(default = "calm_days")]
    pub calm_days: u16,
    /// The share, in percent, of what is new in a theme that wakes its worn pushes.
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
    /// Days during which whoever moved a place can still be blamed for it.
    #[serde(default = "Rules::default_author_days")]
    pub author_days: u32,
    /// Years during which every fact is kept.
    #[serde(default = "Rules::default_fact_years")]
    pub fact_years: u16,
    /// Days over which what a group does is told as one fact.
    #[serde(default = "Rules::default_tally_days")]
    pub tally_days: u16,
    /// The most times a day a field of rocks may strike one ship.
    #[serde(default = "Rules::default_most_strikes")]
    pub most_strikes: u16,
    /// The most packets the members of a group who hold an effect are kept in.
    #[serde(default = "Rules::default_effect_packets")]
    pub effect_packets: u16,
    /// Days between two checks of the groups that split.
    #[serde(default = "Rules::default_sorting_days")]
    pub sorting_days: u16,
    /// The share of a group, in percent, each camp needs for it to split.
    #[serde(default = "Rules::default_split_share")]
    pub split_share: u8,
    /// The segments past which a member is far.
    #[serde(default = "Rules::default_split_segment")]
    pub split_segment: u8,
    /// The most groups at one place.
    #[serde(default = "Rules::default_groups_per_place")]
    pub groups_per_place: u16,
    /// The most two groups that make one differ, in points of percent.
    #[serde(default = "Rules::default_merge_gap")]
    pub merge_gap: u8,
    /// How many people a crowd weighs as on a mood: pairs of people and weight.
    #[serde(default = "Rules::default_crowd_curve")]
    pub crowd_curve: Vec<[u32; 2]>,
    /// The number that says how large a crowd its bearer is used to.
    #[serde(default)]
    pub crowd_habit: Option<String>,
    /// How close to its target, in points, a value counts as arrived.
    #[serde(default = "Rules::default_arrived")]
    pub arrived: u8,
    /// The least and the most a property changes the speed of a bar, in percent.
    #[serde(default = "Rules::default_speed_ratio")]
    pub speed_ratio: [u16; 2],
    /// What each segment of a bar counts for in days and speeds, in percent.
    #[serde(default = "Rules::default_day_factors")]
    pub day_factors: Vec<u16>,
}

fn bar() -> [i64; 2] {
    [-100, 100]
}

fn turn_keeps() -> u8 {
    70
}

fn slowest() -> u8 {
    5
}

fn calm_days() -> u16 {
    60
}

/// One action. Exactly one of the deeds is written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionEntry {
    /// `actor` (default), `place` or `present`.
    #[serde(default)]
    pub on: Target,
    /// Only those with this tag.
    pub with_tag: Option<String>,
    /// The property to change.
    pub change: Option<String>,
    /// By how many points.
    pub by: Option<i64>,
    /// Whether the change stays. A number always does.
    #[serde(default)]
    pub lasting: bool,
    /// For a change: how the one it is done to gets used to it.
    pub wears: Option<WearsEntry>,
    /// The tag to give.
    pub add_tag: Option<String>,
    /// The tag to take away.
    pub remove_tag: Option<String>,
    /// The effect to put.
    pub put_effect: Option<String>,
    /// The effect to take away.
    pub remove_effect: Option<String>,
    /// The profile to add.
    pub add_profile: Option<String>,
    /// How much of the added profile, from 0 to 100.
    pub degree: Option<u8>,
    /// The added profile to end.
    pub remove_profile: Option<String>,
}

/// How an action is got used to.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WearsEntry {
    /// The times after which one is used to it.
    pub times: u16,
    /// What is still felt of it then, in percent.
    pub lasting: u8,
    /// Days without it for half of those times to be forgotten.
    pub recover_days: u32,
    /// The property of the target that changes `recover_days`.
    pub days_property: Option<String>,
    /// Which way it changes them: `shorter` or `longer`.
    pub days_with: Option<Stretch>,
}

/// A trigger.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerEntry {
    /// The name shown.
    pub name: String,
    /// Every condition that must hold.
    pub when: Vec<ConditionEntry>,
    /// The chance each day, in percent.
    #[serde(default = "certain")]
    pub chance: u16,
    /// Days before the same act can happen again to the same actor.
    pub wait_days: u32,
}

fn certain() -> u16 {
    100
}

/// One condition: a property with `at_least` or `at_most`, or `has` or `lacks` a tag.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionEntry {
    /// `actor` (default) or `place`.
    #[serde(default)]
    pub on: Target,
    /// The property.
    pub property: Option<String>,
    /// Its lowest value.
    pub at_least: Option<i64>,
    /// Its highest value.
    pub at_most: Option<i64>,
    /// For a risk: the value where it starts.
    pub risk_from: Option<i64>,
    /// For a risk: the value where it is at its most, below `risk_from` when falling values risk.
    pub risk_to: Option<i64>,
    /// For a risk: the chance each day at `risk_to`, in percent.
    pub percent: Option<u16>,
    /// For a risk: 1 rises in a straight line, 2 (the default) and 3 slowly at first.
    pub curve: Option<u8>,
    /// For a risk: a number of the actor, the more of it the less likely.
    pub less_with: Option<String>,
    /// For a risk: a number of the actor, the more of it the likelier.
    pub more_with: Option<String>,
    /// A tag that must be there.
    pub has: Option<String>,
    /// A tag that must not.
    pub lacks: Option<String>,
    /// For a group: the least share of its members the value must be true of, in percent.
    pub share: Option<u8>,
}

/// A profile added to an entity.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedEntry {
    /// Its name.
    pub name: String,
    /// How much of it, from 0 to 100.
    #[serde(default = "whole")]
    pub degree: u8,
}

fn whole() -> u8 {
    100
}
