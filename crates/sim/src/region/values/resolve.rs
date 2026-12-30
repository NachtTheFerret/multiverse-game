//! The value of a property for an entity, and where it comes from. The reasons are built each
//! time they are asked for, and never kept.

use crate::catalog::records::{Profile, Property};
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::region::effects::{self, ALL_MEMBERS, ActiveEffect, Applied};
use crate::region::entity::Entity;
use crate::region::gained::brought;
use crate::region::{EntityError, Region, group};
use crate::value::Value;

/// What one profile says about the property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    /// The profile asked.
    pub profile: Id<Profile>,
    /// Its starting value, if it gives one.
    pub base: Option<Value>,
}

/// One source asked for the resting value, in the order they are asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The entity's own resting value.
    Own(Option<Value>),
    /// The birth profile and its parents, without the root of the type.
    Birth(Vec<Answer>),
    /// The added profile that brought the property, and its parents.
    Brought(Vec<Answer>),
    /// A group or place it lives in: its own value, then its profiles.
    Home {
        /// The group or place.
        entity: Id<Entity>,
        /// Its own resting value.
        own: Option<Value>,
        /// Its profiles, without the root of its type.
        profiles: Vec<Answer>,
    },
    /// What a home left in another system gave.
    Remembered(Value),
    /// The root profile of the type, or zero.
    Default(Answer),
}

impl Resolution {
    // Whether nothing wrote it: no source gave a resting value, nothing moved it and no
    // effect touches it. What is read then is a mere zero.
    pub(crate) fn unwritten(&self) -> bool {
        let silent =
            matches!(self.steps.last(), Some(Step::Default(answer)) if answer.base.is_none());
        silent && self.effects.is_empty() && self.moment == self.rest
    }

    // What a home answered, if the value comes from one.
    pub(in crate::region) fn home_value(&self) -> Option<Value> {
        match self.steps.last()? {
            Step::Home { own, profiles, .. } => {
                own.or_else(|| profiles.iter().find_map(|answer| answer.base))
            }
            Step::Remembered(value) => Some(*value),
            _ => None,
        }
    }
}

/// A value with its reasons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// What is read and shown: the current value with its effects, within its limits.
    pub value: Value,
    /// The current value before effects.
    pub moment: Value,
    /// The effects that touch this property, counted or not.
    pub effects: Vec<Applied>,
    /// The value it comes back to when nothing pushes it.
    pub rest: Value,
    /// Whether the limits changed what the answering source said, or what is read.
    pub limited: bool,
    /// The limits and pace for this entity.
    pub limits: Limits,
    /// How far what is stored may go: the limits of the profiles, widened by effects.
    pub reach: (Value, Value),
    /// The sources asked, ending with the one that answered.
    pub steps: Vec<Step>,
}

impl Region {
    /// The value of a property for an entity, with its reasons.
    pub fn resolve(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Resolution, EntityError> {
        let on_entity = self.effects_of(catalog, self.entity(id)?)?;
        self.resolve_with(catalog, id, property, &on_entity)
    }

    // The same, for whoever already knows the effects of the entity: they are the same for
    // all its properties.
    pub(in crate::region) fn resolve_with(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
        on_entity: &[ActiveEffect],
    ) -> Result<Resolution, EntityError> {
        let entity = self.entity(id)?;
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let model = self.model(catalog, entity, property);
        let model = model.ok_or(EntityError::NotItsProperty(property))?;
        let own = catalog.limits(model, row);
        let limits = effects::limits(catalog, on_entity, row, own);
        let mut steps = Vec::new();
        let found = self.rest(catalog, entity, model, property, &mut steps)?;
        // What is stored may go where an effect opens the way, and is never dragged back by one
        // that narrows it: the limits of the moment apply last, to what is read.
        let reach = (own.min.min(limits.min), own.max.max(limits.max));
        let rest = found.clamp(reach.0, reach.1);
        // A value is only kept when it differs from the resting one.
        // A group spread over a bar is where its members are, on average.
        let current = self.mean(id, property).unwrap_or_else(|| {
            let own = self.values.get(&(id, property));
            own.map_or(rest, |own| own.value)
        });
        let moment = current.clamp(reach.0, reach.1);
        // Effects are counted here and nowhere else: they never enter what is stored.
        let (value, effects) = effects::modify(catalog, on_entity, row, moment);
        // A group that holds an effect in part reads the average of what each of its members
        // reads.
        let read = if on_entity.iter().any(|active| active.held < ALL_MEMBERS) {
            let parts = self.parts(id, property).map(|(segment, part)| {
                let on = self.on_part(catalog, on_entity, id, property, segment);
                let read = group::read_of(catalog, &on, row, limits, part.value);
                (read.thousandths(), part.count)
            });
            group::average(parts).map_or_else(
                || group::read_of(catalog, on_entity, row, limits, moment),
                Value::from_thousandths,
            )
        } else {
            value.clamp(limits.min, limits.max)
        };
        Ok(Resolution {
            value: read,
            moment,
            effects,
            rest,
            limited: found != rest || read != value,
            limits,
            reach,
            steps,
        })
    }

    // Asks each source in turn, noting it, and stops at the first that answers.
    fn rest(
        &self,
        catalog: &Catalog,
        entity: &Entity,
        model: Id<Profile>,
        property: Id<Property>,
        steps: &mut Vec<Step>,
    ) -> Result<Value, EntityError> {
        let own = self.own_base(entity.id, property);
        steps.push(Step::Own(own));
        if let Some(value) = own {
            return Ok(value);
        }

        let birth = entity.birth_profile_id;
        let (answers, value) = ask(catalog, birth, birth, property);
        steps.push(Step::Birth(answers));
        if let Some(value) = value {
            return Ok(value);
        }
        if model != birth {
            let (answers, value) = ask(catalog, birth, model, property);
            steps.push(Step::Brought(answers));
            if let Some(value) = value {
                return Ok(value);
            }
        }

        let mut next = entity
            .lives_in_id
            .filter(|_| !catalog.replaces_copy(property));
        while let Some(id) = next {
            // A home in another system is not read: what it gave is remembered.
            let Some(home) = self.entities.get(&id) else {
                if let Some(&value) = self.remembered.get(&(entity.id, property)) {
                    steps.push(Step::Remembered(value));
                    return Ok(value);
                }
                break;
            };
            // A home that lacks the property answers nothing.
            let model = self.model(catalog, home, property);
            let own = self.own_base(id, property).filter(|_| model.is_some());
            let mut profiles = Vec::new();
            let mut said = None;
            if let Some(model) = model.filter(|_| own.is_none()) {
                // As for the entity: its birth first, then the profile that gave the property.
                let birth = home.birth_profile_id;
                (profiles, said) = ask(catalog, birth, birth, property);
                if said.is_none() && model != birth {
                    let (more, value) = ask(catalog, birth, model, property);
                    profiles.extend(more);
                    said = value;
                }
            }
            steps.push(Step::Home {
                entity: id,
                own,
                profiles,
            });
            if let Some(value) = own.or(said) {
                return Ok(value);
            }
            next = home.lives_in_id;
        }

        let root = catalog
            .lineage(entity.birth_profile_id)
            .last()
            .ok_or(EntityError::UnknownProfile(entity.birth_profile_id))?;
        let answer = Answer {
            profile: root.id,
            base: root.values.get(&property).and_then(|rule| rule.base),
        };
        steps.push(Step::Default(answer));
        Ok(answer.base.unwrap_or(Value::ZERO))
    }

    fn own_base(&self, id: Id<Entity>, property: Id<Property>) -> Option<Value> {
        self.values.get(&(id, property)).and_then(|own| own.base)
    }
}

// The profile and its parents, without the root of the birth type, up to the first that gives a
// starting value.
fn ask(
    catalog: &Catalog,
    birth: Id<Profile>,
    profile: Id<Profile>,
    property: Id<Property>,
) -> (Vec<Answer>, Option<Value>) {
    let mut answers = Vec::new();
    for profile in brought(catalog, birth, profile) {
        let base = profile.values.get(&property).and_then(|rule| rule.base);
        answers.push(Answer {
            profile: profile.id,
            base,
        });
        if base.is_some() {
            return (answers, base);
        }
    }
    (answers, None)
}
