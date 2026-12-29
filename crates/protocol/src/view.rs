//! What the inspector shows, built from the world. It computes no rule: it asks `sim`.

use serde::{Deserialize, Serialize};
use sim::catalog::Catalog;
use sim::catalog::records::{Carrier, Profile, PropertyKind};
use sim::id::Id;
use sim::region::entity::Entity;
use sim::region::{Answer, Region, Step};
use sim::value::Value;
use sim::world::World;
use ts_rs::TS;

mod movement;

pub use movement::{
    EffectStatusView, EffectView, FactView, History, MovementView, PointView, PushView, ScopeView,
    SensitivityView, SourceView, ThresholdView, day_of,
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
        // Zero when the root profile says nothing: the browser shows what sim answers.
        Step::Default(said) => StepView::Default {
            answer: AnswerView {
                value: shown(Some(said.base.unwrap_or(Value::ZERO))),
                ..answer(said)
            },
        },
    })
}
