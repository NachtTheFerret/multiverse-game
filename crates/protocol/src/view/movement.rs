//! What makes values move, as the inspector shows it: pushes, effects, curves and facts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim::catalog::Catalog;
use sim::catalog::records::{Condition, Property, Scope, Target, Test};
use sim::id::Id;
use sim::region::entity::Entity;
use sim::region::{Applied, EffectSource, EffectStatus, EntityError, Push, Region};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::value::Value;
use sim::world::World;
use ts_rs::TS;

use super::{Link, link, name_of, profile_name};

// Changes of one value that the curve keeps, the oldest forgotten first.
const POINTS: usize = 400;
const FACTS: usize = 20;

/// The day of a moment, counted from 1.
pub fn day_of(at: GameTime) -> u32 {
    u32::try_from(at.seconds() / SECONDS_PER_DAY + 1).unwrap_or(u32::MAX)
}

// The days a value changed on, with what it became, the oldest first.
type Changes = Vec<(u32, Value)>;

/// What each value was, day after day. It lives in memory only.
#[derive(Debug, Default)]
pub struct History {
    changes: BTreeMap<(Id<Entity>, Id<Property>), Changes>,
}

impl History {
    /// Notes the values of today. A value that did not change takes no room.
    pub fn record(&mut self, world: &World, catalog: &Catalog) -> Result<(), EntityError> {
        let today = day_of(world.now());
        for region in world.regions() {
            for (entity, property, value) in region.values_read(catalog)? {
                let points = self.changes.entry((entity, property)).or_default();
                if points.last().is_none_or(|&(_, last)| last != value) {
                    points.push((today, value));
                }
                if points.len() > POINTS {
                    points.remove(0);
                }
            }
        }
        Ok(())
    }

    fn points(&self, entity: Id<Entity>, property: Id<Property>) -> Vec<PointView> {
        let points = self.changes.get(&(entity, property)).into_iter().flatten();
        points
            .map(|&(day, value)| PointView {
                day,
                value: value.to_string(),
            })
            .collect()
    }
}

/// The value of one day, kept until the next point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PointView {
    /// The day, counted from 1.
    pub day: u32,
    /// The value from that day on.
    pub value: String,
}

/// Where a link finds its sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScopeView {
    /// The entity itself.
    Itself,
    /// What it lives or is in.
    Contents,
    /// Those at the same place.
    Contacts,
    /// Those who live or are in it.
    Container,
}

/// One entity a push reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SourceView {
    /// Who.
    pub entity: Link,
    /// What is read on it.
    pub value: String,
    /// What that weighs: the level of a bar.
    pub weight: String,
}

/// How much the pushed entity cares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SensitivityView {
    /// The property that says it.
    pub name: String,
    /// Its value.
    pub value: String,
    /// What the push is multiplied by.
    pub factor: String,
}

/// What the place lets through of a push between contacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlaceView {
    /// The place.
    pub at: Link,
    /// The number of the place that says it.
    pub name: String,
    /// Its value there.
    pub value: String,
    /// What the push is multiplied by.
    pub factor: String,
}

/// One link pushing a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PushView {
    /// The name of the link.
    pub link: String,
    /// The property read on the sources.
    pub what: String,
    /// Where they are.
    pub scope: ScopeView,
    /// Who, the heaviest first.
    pub sources: Vec<SourceView>,
    /// Their average weight.
    pub weight: String,
    /// The strength of the link.
    pub strength: String,
    /// How much the entity cares, when the link asks.
    pub sensitivity: Option<SensitivityView>,
    /// How much the place lets through, when the link counts where the contacts are.
    pub place: Option<PlaceView>,
    /// The points that count: the push, and what getting used to it changes.
    pub amount: String,
    /// What getting used to it adds, or takes away; "0" for a push that does not change.
    pub worn: String,
}

/// Why an effect counts or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EffectStatusView {
    /// It counts.
    Counted,
    /// Another effect cancels it.
    Cut,
    /// A stronger one of its family takes its place.
    Weaker,
    /// The entity lacks the tags it needs.
    TagsMissing,
    /// It reaches others than the one that has it.
    Elsewhere,
}

/// What one effect does to a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EffectView {
    /// Its name.
    pub name: String,
    /// The profiles that give it.
    pub profiles: Vec<String>,
    /// Whether it is also put on the entity itself.
    pub own: bool,
    /// The places it comes from, for one that reaches those there or living there.
    pub places: Vec<String>,
    /// The points added.
    pub add: String,
    /// The percentage added.
    pub percent: String,
    /// Whether it counts.
    pub status: EffectStatusView,
    /// The effects that cancel it, when it is cut.
    pub cut_by: Vec<String>,
}

/// A bound a trigger watches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ThresholdView {
    /// The property watched.
    pub property: String,
    /// The act it helps to set off.
    pub act: String,
    /// Whether the value must be at least the bound, rather than at most.
    pub at_least: bool,
    /// Whether the act only gets likelier past the bound, rather than happening there.
    pub risk: bool,
    /// The bound.
    pub value: String,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FactView {
    /// Its day.
    pub day: u32,
    /// What was done.
    pub act: String,
    /// By whom.
    pub actor: Link,
    /// Who it was aimed at.
    pub against: Option<Link>,
    /// The bounds its trigger watches on the actor.
    pub because: Vec<ThresholdView>,
    /// For a group, how many of its members did it, over the days the fact tells.
    pub members: Option<u32>,
}

/// How a value moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MovementView {
    /// The value it comes back to when nothing pushes it.
    pub rest: String,
    /// Today's value before effects.
    pub moment: String,
    /// The most it moves in a day.
    pub speed: String,
    /// For a bar, the most points it moves in a day.
    pub most: String,
    /// Where the pushes send it.
    pub target: String,
    /// What pushes it.
    pub pushes: Vec<PushView>,
    /// The points of all the pushes together.
    pub total: String,
    /// The effects on it.
    pub effects: Vec<EffectView>,
    /// The bounds watched on it.
    pub thresholds: Vec<ThresholdView>,
    /// Its past values.
    pub history: Vec<PointView>,
}

pub(super) fn movement(
    region: &Region,
    catalog: &Catalog,
    history: &History,
    entity: Id<Entity>,
    property: Id<Property>,
) -> Result<MovementView, EntityError> {
    let ahead = region.outlook(catalog, entity, property)?;
    let pushes = ahead
        .pushes
        .iter()
        .filter_map(|push| push_view(region, catalog, entity, push));
    let effects = ahead.found.effects.iter();
    let total = ahead.pushes.iter().map(|push| push.amount.plus(push.worn));
    let total = total.fold(Value::ZERO, Value::plus);
    Ok(MovementView {
        rest: ahead.found.rest.to_string(),
        moment: ahead.found.moment.to_string(),
        speed: ahead.speed.to_string(),
        most: ahead.most.to_string(),
        target: ahead.target.to_string(),
        pushes: pushes.collect(),
        total: total.to_string(),
        effects: effects
            .filter_map(|applied| effect_view(region, catalog, applied))
            .collect(),
        thresholds: thresholds(catalog)
            .filter(|(id, _)| *id == property)
            .map(|(_, threshold)| threshold)
            .collect(),
        history: history.points(entity, property),
    })
}

// Every bound an act's trigger watches on its actor, with the property it is about.
fn thresholds(catalog: &Catalog) -> impl Iterator<Item = (Id<Property>, ThresholdView)> {
    catalog.profiles().flat_map(move |act| {
        let trigger = act.trigger_id.and_then(|id| catalog.trigger(id));
        let conditions = trigger.into_iter().flat_map(|trigger| &trigger.conditions);
        conditions.filter_map(move |condition| threshold(catalog, &act.name, condition))
    })
}

fn threshold(
    catalog: &Catalog,
    act: &str,
    condition: &Condition,
) -> Option<(Id<Property>, ThresholdView)> {
    if condition.on != Target::Actor {
        return None;
    }
    let (property, value, at_least, risk) = match condition.test {
        Test::AtLeast { property, value } => (property, value, true, false),
        Test::AtMost { property, value } => (property, value, false, false),
        // The line where the risk starts.
        Test::Risk {
            property, from, to, ..
        } => (property, from, to > from, true),
        Test::Has { .. } | Test::Lacks { .. } => return None,
    };
    let view = ThresholdView {
        property: catalog.property(property)?.name.clone(),
        act: act.to_owned(),
        at_least,
        risk,
        value: value.to_string(),
    };
    Some((property, view))
}

fn push_view(
    region: &Region,
    catalog: &Catalog,
    entity: Id<Entity>,
    push: &Push,
) -> Option<PushView> {
    let row = catalog.links().find(|row| row.id == push.link)?;
    let name = |id| catalog.property(id).map(|property| property.name.clone());
    let read = |of, property| {
        let found = region.resolve(catalog, of, property).ok()?;
        Some(found.value.to_string())
    };
    let thousandths = |number| Value::from_thousandths(number).to_string();
    let sources = push.sources.iter().filter_map(|source| {
        Some(SourceView {
            entity: link(region, source.id)?,
            value: read(source.id, row.intensity_property_id)?,
            weight: thousandths(source.intensity),
        })
    });
    Some(PushView {
        link: row.name.clone(),
        what: name(row.intensity_property_id)?,
        scope: match row.scope {
            Scope::Itself => ScopeView::Itself,
            Scope::Contents => ScopeView::Contents,
            Scope::Contacts => ScopeView::Contacts,
            Scope::Container => ScopeView::Container,
        },
        sources: sources.collect(),
        weight: thousandths(push.intensity),
        strength: row.coefficient.to_string(),
        // None when the pushed one does not have the property: it then reacts as anyone.
        sensitivity: row.sensitivity_property_id.and_then(|property| {
            Some(SensitivityView {
                name: name(property)?,
                value: read(entity, property)?,
                factor: thousandths(push.sensitivity),
            })
        }),
        // None where the place does not have the number: the push is then felt in full.
        place: row.place_property_id.and_then(|property| {
            let at = region.entity(entity).ok()?.located_in_id?;
            Some(PlaceView {
                at: link(region, at)?,
                name: name(property)?,
                value: read(at, property)?,
                factor: thousandths(push.place),
            })
        }),
        amount: push.amount.plus(push.worn).to_string(),
        worn: push.worn.to_string(),
    })
}

fn effect_view(region: &Region, catalog: &Catalog, applied: &Applied) -> Option<EffectView> {
    let profiles = applied.sources.iter().filter_map(|source| match source {
        EffectSource::Profile(id) => Some(profile_name(catalog, *id)),
        EffectSource::Own | EffectSource::From(_) => None,
    });
    let places = applied.sources.iter().filter_map(|source| match source {
        EffectSource::From(place) => region.entity(*place).ok().map(name_of),
        EffectSource::Profile(_) | EffectSource::Own => None,
    });
    Some(EffectView {
        name: catalog.effect(applied.effect)?.name.clone(),
        profiles: profiles.collect(),
        own: applied.sources.contains(&EffectSource::Own),
        places: places.collect(),
        add: applied.add.to_string(),
        // Ten-thousandths of the whole are hundredths of a percent.
        percent: Value::from_thousandths(applied.percent.saturating_mul(10)).to_string(),
        status: match applied.status {
            EffectStatus::Counted => EffectStatusView::Counted,
            EffectStatus::Cut => EffectStatusView::Cut,
            EffectStatus::Weaker => EffectStatusView::Weaker,
            EffectStatus::TagsMissing => EffectStatusView::TagsMissing,
            EffectStatus::Elsewhere => EffectStatusView::Elsewhere,
        },
        cut_by: applied
            .cut_by
            .iter()
            .filter(|&&by| by != applied.effect)
            .filter_map(|&by| Some(catalog.effect(by)?.name.clone()))
            .collect(),
    })
}

// The latest facts of the region, the newest first.
pub(super) fn facts(region: &Region, catalog: &Catalog) -> Vec<FactView> {
    newest(region, catalog, None, FACTS)
}

// Those of one entity, as far back as a curve goes.
pub(super) fn marks(region: &Region, catalog: &Catalog, actor: Id<Entity>) -> Vec<FactView> {
    newest(region, catalog, Some(actor), POINTS)
}

fn newest(
    region: &Region,
    catalog: &Catalog,
    actor: Option<Id<Entity>>,
    most: usize,
) -> Vec<FactView> {
    let mut latest: Vec<_> = region
        .facts()
        .filter(|fact| actor.is_none_or(|actor| fact.actor_id == actor))
        .collect();
    // What landed here from another system is not in the order of the identifiers.
    latest.sort_by_key(|fact| std::cmp::Reverse((fact.at, fact.id)));
    latest
        .into_iter()
        .take(most)
        .filter_map(|fact| {
            let act = catalog.profile(fact.act_profile_id)?;
            let because = thresholds_of(catalog, act.id);
            Some(FactView {
                day: day_of(fact.at),
                act: act.name.clone(),
                actor: link(region, fact.actor_id)?,
                against: fact.aim.and_then(|aim| link(region, aim.entity_id)),
                because,
                members: fact.members,
            })
        })
        .collect()
}

fn thresholds_of(catalog: &Catalog, act: Id<sim::catalog::records::Profile>) -> Vec<ThresholdView> {
    let row = catalog.profile(act);
    let trigger = row.and_then(|row| catalog.trigger(row.trigger_id?));
    let name = profile_name(catalog, act);
    let conditions = trigger.into_iter().flat_map(|trigger| &trigger.conditions);
    conditions
        .filter_map(|condition| threshold(catalog, &name, condition))
        .map(|(_, view)| view)
        .collect()
}

#[cfg(test)]
mod tests;
