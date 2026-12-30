//! What the inspector shows, built from the world. It computes no rule: it asks `sim`.

use serde::{Deserialize, Serialize};
use sim::catalog::Catalog;
use sim::catalog::records::{Carrier, Profile, PropertyKind};
use sim::id::Id;
use sim::region::entity::Entity;
use sim::region::{ALL_MEMBERS, Answer, Region, Step};
use sim::value::Value;
use sim::world::World;
use ts_rs::TS;

mod map;
mod movement;

pub use map::{
    AboardView, BodyView, MapPoint, MapView, PathPoint, ShipView, TripView, ZoneView, map_view,
};
pub use movement::{
    EffectStatusView, EffectView, FactView, History, MovementView, PlaceView, PointView, PushView,
    ScopeView, SensitivityView, SourceView, ThresholdView, day_of,
};

/// An entity in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EntitySummary {
    /// Its identifier.
    pub id: String,
    /// Its name, or its identifier if it has none.
    pub name: String,
    /// The type of its birth profile.
    pub kind: String,
    /// Its birth profile.
    pub profile: String,
    /// How many it stands for, if it is a group.
    pub headcount: Option<u32>,
}

/// Another entity, to click on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Link {
    /// Its identifier.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// Everything about one entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EntityView {
    /// Its identifier.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its birth profile.
    pub birth_profile: String,
    /// The profiles it gained since.
    pub added_profiles: Vec<String>,
    /// Its tags.
    pub tags: Vec<String>,
    /// Where it lives, from the nearest outwards.
    pub lives_in: Vec<Link>,
    /// Where it is.
    pub located_in: Option<Link>,
    /// Every property with its reasons.
    pub values: Vec<ValueView>,
    /// What happened lately around it, the newest first.
    pub facts: Vec<FactView>,
    /// Everything it did that is still known, the newest first: the marks on its curves.
    pub marks: Vec<FactView>,
    /// How its members differ, if it is a group.
    pub group: Option<GroupView>,
}

/// What a group has and one person does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GroupView {
    /// How many members it has.
    pub members: u32,
    /// Its bars.
    pub bars: Vec<GroupBarView>,
    /// The effects only a part of it has.
    pub partial_effects: Vec<PartialEffectView>,
}

/// An effect that only some members of a group have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PartialEffectView {
    /// Its name.
    pub name: String,
    /// The percentage of the members who have it, to two decimals.
    pub percent: String,
}

/// The members of a group on one bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GroupBarView {
    /// The identifier of the property.
    pub property: String,
    /// How many are read in each segment, from the lowest to the highest.
    pub segments: Vec<u32>,
    /// Its temperaments, from the lowest. Empty when all its members are alike.
    pub temperaments: Vec<TemperamentView>,
    /// Where its members stand against a split. None in a world that never splits groups.
    pub split: Option<SplitView>,
}

/// What a bar says of a split of the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SplitView {
    /// How many members are far below.
    pub below: u32,
    /// How many members are far above.
    pub above: u32,
    /// How many it takes on each side.
    pub needed: u32,
    /// The value they are past, on either side.
    pub bound: String,
    /// Whether their place already has as many groups as the world allows.
    pub full: bool,
    /// Whether two camps on this bar split a group at all.
    pub splits: bool,
}

/// The members of one temperament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemperamentView {
    /// How many they are.
    pub count: u32,
    /// Where they come back to.
    pub rest: String,
    /// Where their bar is today.
    pub now: String,
}

/// One property of an entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ValueView {
    /// The identifier of the property.
    pub property: String,
    /// Its name.
    pub name: String,
    /// Whether it is a bar, on both sides of zero, or a plain number.
    pub is_bar: bool,
    /// The lowest and highest any bar of this world goes, for drawing one.
    pub bar_bounds: [String; 2],
    /// Whether it belongs to the body rather than the mind.
    pub of_body: bool,
    /// The value, in points, within the limits below.
    pub value: String,
    /// The lowest value for this entity: a source below it is raised to it.
    pub min: String,
    /// The highest value for this entity: a source above it is lowered to it.
    pub max: String,
    /// Whether the limits changed what the answering source said.
    pub limited: bool,
    /// The sources asked in order; the last one answered.
    pub steps: Vec<StepView>,
    /// How it moves from day to day.
    pub movement: MovementView,
}

/// What one profile says about a property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AnswerView {
    /// The profile.
    pub profile: String,
    /// Its value, if it gives one.
    pub value: Option<String>,
}

/// A group or place asked for the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HomeView {
    /// The group or place.
    pub home: Link,
    /// Its own value.
    pub own: Option<String>,
    /// Its profiles.
    pub profiles: Vec<AnswerView>,
}

/// One source asked for a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum StepView {
    /// The entity's own value.
    Own {
        /// It, if set.
        value: Option<String>,
    },
    /// The birth profile and its parents.
    Birth {
        /// What each said.
        answers: Vec<AnswerView>,
    },
    /// The added profile that brought the property, and its parents.
    Brought {
        /// What each said.
        answers: Vec<AnswerView>,
    },
    /// A group or place it lives in.
    Home {
        /// What it said.
        place: HomeView,
    },
    /// What a home left in another system gave.
    Remembered {
        /// It.
        value: String,
    },
    /// The default of the type, else zero.
    Default {
        /// What the root profile said.
        answer: AnswerView,
    },
}

fn name_of(entity: &Entity) -> String {
    let unnamed = || format!("#{}", entity.id.counter());
    entity.name.clone().unwrap_or_else(unnamed)
}

fn profile_name(catalog: &Catalog, id: Id<Profile>) -> String {
    catalog
        .profile(id)
        .map(|p| p.name.clone())
        .unwrap_or_default()
}

fn link(region: &Region, id: Id<Entity>) -> Option<Link> {
    let entity = region.entity(id).ok()?;
    Some(Link {
        id: id.bits().to_string(),
        name: name_of(entity),
    })
}

/// Every entity of the world, by identifier.
pub fn summaries(world: &World, catalog: &Catalog) -> Vec<EntitySummary> {
    let entities = world.regions().flat_map(Region::entities);
    entities
        .map(|entity| {
            let profile = catalog.profile(entity.birth_profile_id);
            let kind = profile.and_then(|p| catalog.profile_type(p.type_id));
            EntitySummary {
                id: entity.id.bits().to_string(),
                name: name_of(entity),
                kind: kind.map(|kind| kind.name.clone()).unwrap_or_default(),
                profile: profile_name(catalog, entity.birth_profile_id),
                headcount: headcount(world, entity.id),
            }
        })
        .collect()
}

/// The view of the entity with that identifier, if the world holds it.
pub fn entity_view(
    world: &World,
    catalog: &Catalog,
    history: &History,
    id: &str,
) -> Option<EntityView> {
    let id: Id<Entity> = Id::from_bits(id.parse().ok()?);
    // An entity can travel: its identifier names where it was born, not where it is.
    let region = world.regions().find(|region| region.entity(id).is_ok())?;
    let entity = region.entity(id).ok()?;
    let tags = region.tags(catalog, id).ok()?;
    let homes = std::iter::successors(entity.lives_in_id, |&home| {
        region.entity(home).ok()?.lives_in_id
    });
    let values = catalog.properties().filter_map(|property| {
        let found = region.resolve(catalog, id, property.id).ok()?;
        Some(ValueView {
            property: property.id.bits().to_string(),
            name: property.name.clone(),
            is_bar: property.kind != PropertyKind::Number,
            bar_bounds: {
                let (lowest, highest) = catalog.bar_bounds();
                [lowest.to_string(), highest.to_string()]
            },
            of_body: property.carried_by == Carrier::Body,
            value: found.value.to_string(),
            min: found.limits.min.to_string(),
            max: found.limits.max.to_string(),
            limited: found.limited,
            steps: found
                .steps
                .iter()
                .filter_map(|step| step_view(region, catalog, step))
                .collect(),
            movement: movement::movement(region, catalog, history, id, property.id).ok()?,
        })
    });
    Some(EntityView {
        id: id.bits().to_string(),
        name: name_of(entity),
        birth_profile: profile_name(catalog, entity.birth_profile_id),
        added_profiles: region
            .added_profiles(id)
            .filter(|(_, added)| added.until.is_none())
            .map(|(profile, _)| profile_name(catalog, profile))
            .collect(),
        tags: tags
            .iter()
            .filter_map(|tag| catalog.tag(tag.tag).map(|t| t.name.clone()))
            .collect(),
        lives_in: homes.filter_map(|home| link(region, home)).collect(),
        located_in: entity.located_in_id.and_then(|place| link(region, place)),
        values: values.collect(),
        facts: movement::facts(region, catalog),
        marks: movement::marks(region, catalog, id),
        group: group_view(region, catalog, id),
    })
}

fn headcount(world: &World, id: Id<Entity>) -> Option<u32> {
    let group = world.regions().find_map(|region| region.group(id));
    group.map(|group| group.headcount)
}

fn group_view(region: &Region, catalog: &Catalog, id: Id<Entity>) -> Option<GroupView> {
    let members = region.group(id)?.headcount;
    let bars = catalog.properties().filter_map(|property| {
        // A number, or a property the group lacks, has no segments.
        let segments = region.distribution(catalog, id, property.id).ok()?;
        let temperaments = region.temperaments(catalog, id, property.id).ok()?;
        let split = region
            .camps(catalog, id, property.id)
            .map(|camps| SplitView {
                below: camps.below,
                above: camps.above,
                needed: camps.needed,
                bound: camps.bound.to_string(),
                full: camps.full,
                splits: camps.splits,
            });
        Some(GroupBarView {
            split,
            property: property.id.bits().to_string(),
            segments: segments
                .into_iter()
                .map(|count| u32::try_from(count).unwrap_or(u32::MAX))
                .collect(),
            temperaments: temperaments
                .into_iter()
                .map(|each| TemperamentView {
                    count: each.count,
                    rest: each.rest.to_string(),
                    now: each.now.to_string(),
                })
                .collect(),
        })
    });
    let effects = region.effects(catalog, id).ok()?;
    let partial_effects = effects
        .into_iter()
        .filter(|effect| effect.held < ALL_MEMBERS)
        .filter_map(|effect| {
            // Hundredths of a percent, from a share in millionths.
            let hundredths = effect.held / (ALL_MEMBERS / 10_000);
            Some(PartialEffectView {
                name: catalog.effect(effect.effect)?.name.clone(),
                percent: format!("{}.{:02}", hundredths / 100, hundredths % 100),
            })
        });
    Some(GroupView {
        members,
        bars: bars.collect(),
        partial_effects: partial_effects.collect(),
    })
}

fn step_view(region: &Region, catalog: &Catalog, step: &Step) -> Option<StepView> {
    let shown = |value: Option<Value>| value.map(|value| value.to_string());
    let answer = |said: &Answer| AnswerView {
        profile: profile_name(catalog, said.profile),
        value: shown(said.base),
    };
    Some(match step {
        Step::Own(value) => StepView::Own {
            value: shown(*value),
        },
        Step::Birth(answers) => StepView::Birth {
            answers: answers.iter().map(answer).collect(),
        },
        Step::Brought(answers) => StepView::Brought {
            answers: answers.iter().map(answer).collect(),
        },
        Step::Home {
            entity,
            own,
            profiles,
        } => StepView::Home {
            place: HomeView {
                home: link(region, *entity)?,
                own: shown(*own),
                profiles: profiles.iter().map(answer).collect(),
            },
        },
        Step::Remembered(value) => StepView::Remembered {
            value: value.to_string(),
        },
        // Zero when the root profile says nothing: the browser shows what sim answers.
        Step::Default(said) => StepView::Default {
            answer: AnswerView {
                value: shown(Some(said.base.unwrap_or(Value::ZERO))),
                ..answer(said)
            },
        },
    })
}
