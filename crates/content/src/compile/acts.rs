//! Turns triggers and actions of the files into rows of the catalogue.

use sim::catalog::records::{Action, ActionWear, Condition, Deed, Sway, Test, Trigger};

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
    let risky = entry.risk_from.is_some()
        || entry.risk_to.is_some()
        || entry.percent.is_some()
        || entry.curve.is_some()
        || entry.less_with.is_some()
        || entry.more_with.is_some();
    if risky {
        return risk(by, entry, book);
    }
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
    Ok(Condition {
        on: entry.on,
        test,
        share: entry.share,
    })
}

// A condition that is a risk: a property, where it starts and ends, and the chance there.
fn risk(by: &str, entry: &ConditionEntry, book: &IdBook) -> Result<Condition, ContentError> {
    let unclear = || ContentError::Unclear(by.to_owned());
    let property = |name: &String| book.properties.find(by, "property", name);
    let with = match (&entry.less_with, &entry.more_with) {
        (Some(of), None) => Some((property(of)?, Sway::Less)),
        (None, Some(of)) => Some((property(of)?, Sway::More)),
        (None, None) => None,
        _ => return Err(unclear()),
    };
    let alone = entry.at_least.is_none()
        && entry.at_most.is_none()
        && entry.has.is_none()
        && entry.lacks.is_none();
    let (Some(of), Some(from), Some(to), Some(percent), true) = (
        &entry.property,
        entry.risk_from,
        entry.risk_to,
        entry.percent,
        alone,
    ) else {
        return Err(unclear());
    };
    let most = percent.checked_mul(100);
    let test = Test::Risk {
        property: property(of)?,
        from: points(by, from)?,
        to: points(by, to)?,
        most: most.ok_or_else(|| ContentError::TooLarge(by.to_owned()))?,
        curve: entry.curve.unwrap_or(2),
        with,
    };
    Ok(Condition {
        on: entry.on,
        test,
        share: entry.share,
    })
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
    let wears = entry
        .wears
        .as_ref()
        .map(|wears| {
            let of = wears.days_property.as_ref();
            let of = of.map(|name| book.properties.find(by, "property", name));
            let days_property_id = match (of.transpose()?, wears.days_with) {
                (Some(of), Some(which)) => Some((of, which)),
                (None, None) => None,
                _ => return Err(ContentError::Unclear(by.to_owned())),
            };
            Ok(ActionWear {
                times: wears.times,
                lasting: wears.lasting,
                recover_days: wears.recover_days,
                days_property_id,
            })
        })
        .transpose()?;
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
        wears,
    })
}
