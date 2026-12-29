//! Turns triggers and actions of the files into rows of the catalogue.

use sim::catalog::records::{Action, Condition, Deed, Test, Trigger};

use super::{IdBook, points};
use crate::ContentError;
use crate::files::{ActionEntry, ConditionEntry, EffectEntry, TriggerEntry};

pub(super) fn trigger(entry: &TriggerEntry, book: &mut IdBook) -> Result<Trigger, ContentError> {
    let name = entry.name.as_str();
    let conditions = entry
        .when
        .iter()
        .map(|condition| one_condition(name, condition, book))
        .collect::<Result<_, _>>()?;
    let chance = entry.chance.checked_mul(100);
    Ok(Trigger {
        id: book.triggers.give(name),
        name: entry.name.clone(),
        conditions,
        chance: chance.ok_or_else(|| ContentError::TooLarge(name.to_owned()))?,
        cooldown: u64::from(entry.wait_days) * sim::time::SECONDS_PER_DAY,
    })
}

fn one_condition(
    by: &str,
    entry: &ConditionEntry,
    book: &IdBook,
) -> Result<Condition, ContentError> {
    let property = |name: &String| book.properties.find(by, "property", name);
    let tag = |name: &String| book.tags.find(by, "tag", name);
    let value = |number| points(by, number);
    let test = match (
        &entry.property,
        entry.at_least,
        entry.at_most,
        &entry.has,
        &entry.lacks,
    ) {
        (Some(of), Some(least), None, None, None) => Test::AtLeast {
            property: property(of)?,
            value: value(least)?,
        },
        (Some(of), None, Some(most), None, None) => Test::AtMost {
            property: property(of)?,
            value: value(most)?,
        },
        (None, None, None, Some(has), None) => Test::Has { tag: tag(has)? },
        (None, None, None, None, Some(lacks)) => Test::Lacks { tag: tag(lacks)? },
        _ => return Err(ContentError::Unclear(by.to_owned())),
    };
    Ok(Condition { on: entry.on, test })
}

pub(super) fn actions(entry: &EffectEntry, book: &mut IdBook) -> Result<Vec<Action>, ContentError> {
    let by = entry.name.as_str();
    entry
        .actions
        .iter()
        .map(|action| one_action(by, action, book))
        .collect()
}

fn one_action(by: &str, entry: &ActionEntry, book: &IdBook) -> Result<Action, ContentError> {
    let tag = |name: &String| book.tags.find(by, "tag", name);
    let effect = |name: &String| book.effects.find(by, "effect", name);
    let profile = |name: &String| book.profiles.find(by, "profile", name);
    let mut deeds = Vec::new();
    if let (Some(of), Some(amount)) = (&entry.change, entry.by) {
        deeds.push(Deed::Change {
            property: book.properties.find(by, "property", of)?,
            amount: points(by, amount)?,
            lasting: entry.lasting,
        });
    }
    if let Some(name) = &entry.add_tag {
        deeds.push(Deed::AddTag { tag: tag(name)? });
    }
    if let Some(name) = &entry.remove_tag {
        deeds.push(Deed::RemoveTag { tag: tag(name)? });
    }
    if let Some(name) = &entry.put_effect {
        deeds.push(Deed::PutEffect {
            effect: effect(name)?,
        });
    }
    if let Some(name) = &entry.remove_effect {
        deeds.push(Deed::RemoveEffect {
            effect: effect(name)?,
        });
    }
    if let Some(name) = &entry.add_profile {
        deeds.push(Deed::AddProfile {
            profile: profile(name)?,
            degree: entry.degree.unwrap_or(100),
        });
    }
    if let Some(name) = &entry.remove_profile {
        deeds.push(Deed::RemoveProfile {
            profile: profile(name)?,
        });
    }
    // A degree says how much of an added profile: it means nothing elsewhere.
    let stray = entry.degree.is_some() && entry.add_profile.is_none()
        || entry.change.is_none() && (entry.by.is_some() || entry.lasting)
        || entry.change.is_some() && entry.by.is_none();
    let [deed] = deeds[..] else {
        return Err(ContentError::Unclear(by.to_owned()));
    };
    if stray {
        return Err(ContentError::Unclear(by.to_owned()));
    }
    Ok(Action {
        on: entry.on,
        with_tag: entry.with_tag.as_ref().map(tag).transpose()?,
        deed,
    })
}
