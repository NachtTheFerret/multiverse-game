//! Turns names into identifiers and checks the catalogue.

use std::collections::BTreeMap;

use sim::catalog::records::{Docking, Protection, TripActs, Ways};
use sim::catalog::records::{
    Effect, Handling, Link, Mode, Modifier, PaceOf, Pacing, Profile, ProfileFamily, ProfileTag,
    ProfileType, Property, PropertyRule, Room, Rules, Tag, Trigger, Wear,
};
use sim::catalog::{Catalog, Rows};
use sim::id::{Id, RegionId};
use sim::time::SECONDS_PER_DAY;
use sim::value::Value;

use crate::ContentError;
use crate::files::{EffectEntry, File, LinkEntry, PaceEntry, PropertyEntry, RuleEntry, RulesEntry};

/// The identifiers of one table: a name keeps the identifier it was first given.
#[derive(Debug)]
pub struct Names<T> {
    ids: BTreeMap<String, Id<T>>,
    next: u64,
}

impl<T> Default for Names<T> {
    fn default() -> Self {
        Self {
            ids: BTreeMap::new(),
            next: 1,
        }
    }
}

impl<T> Names<T> {
    /// Records an identifier already given to a name.
    pub fn keep(&mut self, name: String, id: Id<T>) {
        self.next = self.next.max(id.counter() + 1);
        self.ids.insert(name, id);
    }

    // The catalogue belongs to no star system: its identifiers come from region 0.
    fn give(&mut self, name: &str) -> Id<T> {
        if let Some(&id) = self.ids.get(name) {
            return id;
        }
        let id = Id::new(RegionId::default(), self.next);
        self.keep(name.to_owned(), id);
        id
    }

    fn find(&self, by: &str, table: &'static str, name: &str) -> Result<Id<T>, ContentError> {
        self.ids.get(name).copied().ok_or(ContentError::Unknown {
            by: by.to_owned(),
            table,
            name: name.to_owned(),
        })
    }
}

/// The identifiers already given, table by table. Empty for a new world.
#[derive(Debug, Default)]
pub struct IdBook {
    /// Properties.
    pub properties: Names<Property>,
    /// Tags.
    pub tags: Names<Tag>,
    /// Profile types.
    pub types: Names<ProfileType>,
    /// Profile families.
    pub families: Names<ProfileFamily>,
    /// Profiles.
    pub profiles: Names<Profile>,
    /// Effects.
    pub effects: Names<Effect>,
    /// Links.
    pub links: Names<Link>,
    /// Triggers.
    pub triggers: Names<Trigger>,
}

fn points(row: &str, points: i64) -> Result<Value, ContentError> {
    Value::from_points(points).ok_or_else(|| ContentError::TooLarge(row.to_owned()))
}

fn property(id: Id<Property>, entry: &PropertyEntry) -> Result<Property, ContentError> {
    let value = |number| points(&entry.name, number);
    Ok(Property {
        id,
        name: entry.name.clone(),
        kind: entry.kind,
        carried_by: entry.carried_by,
        default_min: value(entry.min)?,
        default_max: value(entry.max)?,
        default_speed: value(entry.speed)?,
        reference: value(entry.reference)?,
        // Named once every property has an identifier.
        pacing: Pacing::default(),
        splits_groups: entry.splits_groups,
    })
}

// What changes the speed of a bar, named once every property is known.
fn pacing(entry: &PropertyEntry, book: &IdBook) -> Result<Pacing, ContentError> {
    let of = |named: &Option<PaceEntry>| {
        let resolve = |pace: &PaceEntry| {
            let property_id = book
                .properties
                .find(&entry.name, "property", &pace.property)?;
            Ok::<_, ContentError>(PaceOf {
                property_id,
                more: pace.more,
            })
        };
        named.as_ref().map(resolve).transpose()
    };
    Ok(Pacing {
        rise: of(&entry.rise_pace)?,
        fall: of(&entry.fall_pace)?,
    })
}

fn rule(row: &str, entry: &RuleEntry) -> Result<PropertyRule, ContentError> {
    let value = |number: Option<i64>| number.map(|number| points(row, number)).transpose();
    Ok(PropertyRule {
        has: entry.has,
        base: value(entry.base)?,
        min: value(entry.min)?,
        max: value(entry.max)?,
        speed: value(entry.speed)?,
    })
}

fn effect(entry: &EffectEntry, book: &mut IdBook) -> Result<Effect, ContentError> {
    let name = entry.name.as_str();
    let property = |of: &String| book.properties.find(name, "property", of);
    let mut modifiers = Vec::new();
    for (of, &amount) in &entry.add {
        modifiers.push(Modifier::Add {
            property: property(of)?,
            amount: points(name, amount)?,
        });
    }
    for (of, &percent) in &entry.percent {
        let ratio = percent.checked_mul(100);
        modifiers.push(Modifier::Percent {
            property: property(of)?,
            ratio: ratio.ok_or_else(|| ContentError::TooLarge(name.to_owned()))?,
        });
    }
    for (of, &amount) in &entry.add_min {
        modifiers.push(Modifier::AddMin {
            property: property(of)?,
            amount: points(name, amount)?,
        });
    }
    for (of, &amount) in &entry.add_max {
        modifiers.push(Modifier::AddMax {
            property: property(of)?,
            amount: points(name, amount)?,
        });
    }
    for (of, &amount) in &entry.add_speed {
        modifiers.push(Modifier::AddSpeed {
            property: property(of)?,
            amount: points(name, amount)?,
        });
    }
    for of in &entry.cut_values {
        modifiers.push(Modifier::CutProperty {
            property: property(of)?,
        });
    }
    for of in &entry.cut {
        modifiers.push(Modifier::CutEffect {
            effect: book.effects.find(name, "effect", of)?,
        });
    }
    // The order in the files says nothing.
    modifiers.sort();
    modifiers.dedup();
    let actions = acts::actions(entry, book)?;
    Ok(Effect {
        actions,
        id: book.effects.give(name),
        name: entry.name.clone(),
        exclusive_family: entry.family.clone(),
        strength: entry.strength,
        duration: entry.days.map(|days| u64::from(days) * SECONDS_PER_DAY),
        tag_mode: entry.needs,
        tags: entry
            .tags
            .iter()
            .map(|tag| book.tags.find(name, "tag", tag))
            .collect::<Result<_, _>>()?,
        modifiers,
        reach: entry.reaches,
    })
}

fn link(entry: &LinkEntry, book: &mut IdBook) -> Result<Link, ContentError> {
    let name = entry.name.as_str();
    let property = |of: &String| book.properties.find(name, "property", of);
    let sensitivity = entry.sensitivity.as_ref().map(property).transpose()?;
    let place = entry.place.as_ref().map(property).transpose()?;
    let of = entry.days_property.as_ref().map(property).transpose()?;
    let refuse = |reason| ContentError::Wear {
        name: entry.name.clone(),
        reason,
    };
    let days_property_id = match (of, entry.days_with) {
        (Some(of), Some(which)) => Some((of, which)),
        (None, None) => None,
        _ => return Err(refuse("`days_property` and `days_with` go together")),
    };
    if entry.lasting.is_some_and(|lasting| lasting > 100) && entry.worsens.is_none() {
        return Err(refuse(
            "a push that gets worse says which way: `worsens` is `up`, `down` or `both`",
        ));
    }
    let wear = entry.days.map(|days| Wear {
        lasting: entry.lasting.unwrap_or(100),
        worsens: entry.worsens.unwrap_or_default(),
        days,
        recover_days: entry.recover_days.unwrap_or(days),
        days_property_id,
        theme: entry.theme.clone(),
    });
    let said = entry.lasting.is_some()
        || entry.recover_days.is_some()
        || entry.theme.is_some()
        || days_property_id.is_some()
        || entry.worsens.is_some();
    if wear.is_none() && said {
        return Err(refuse("a push that changes needs `days`"));
    }
    Ok(Link {
        wear,
        intensity_property_id: property(&entry.from)?,
        sensitivity_property_id: sensitivity,
        changed_property_id: property(&entry.to)?,
        coefficient: points(name, entry.coefficient)?,
        scope: entry.scope,
        replaces_copy: entry.replaces_copy,
        here: entry.here,
        place_property_id: place,
        response: entry.response,
        id: book.links.give(name),
        name: entry.name.clone(),
    })
}

fn rules(entry: &RulesEntry, book: &IdBook) -> Result<Rules, ContentError> {
    let value = |number| points("rules", number);
    let number = |name: &Option<String>| {
        let found = |name| book.properties.find("rules", "property", name);
        name.as_deref().map(found).transpose()
    };
    let [lowest, highest] = entry.bar;
    Ok(Rules {
        bar: [value(lowest)?, value(highest)?],
        levels: entry
            .levels
            .iter()
            .map(|&at| value(at))
            .collect::<Result<_, _>>()?,
        modes: entry
            .modes
            .iter()
            .map(|mode| {
                Ok(Mode {
                    speed: book.properties.find("rules", "property", &mode.speed)?,
                    handling: Handling {
                        acceleration: number(&mode.acceleration)?,
                        front_braking: number(&mode.front_braking)?,
                        turn: number(&mode.turn)?,
                    },
                    clear_of: number(&mode.clear_of)?,
                    danger: mode.danger.unwrap_or(Mode::as_ordinary()),
                    lowers_shields: mode.lowers_shields,
                })
            })
            .collect::<Result<_, ContentError>>()?,
        accepted_risk: entry.accepted_risk,
        risk_property_id: number(&entry.risk)?,
        days_per_year: entry.days_per_year,
        speed_property_id: number(&entry.speed)?,
        protection: entry
            .protection
            .as_ref()
            .map(|it| {
                Ok::<_, ContentError>(Protection {
                    hull_property_id: number(&it.hull)?,
                    shield_property_id: number(&it.shield)?,
                    recharge_property_id: number(&it.recharge)?,
                    raise_property_id: number(&it.raise)?,
                    kept_property_id: number(&it.kept)?,
                })
            })
            .transpose()?
            .unwrap_or_default(),
        docking: entry
            .docking
            .as_ref()
            .map(|docking| {
                Ok::<_, ContentError>(Docking {
                    size_property_id: book.properties.find("rules", "property", &docking.size)?,
                    largest_property_id: book.properties.find(
                        "rules",
                        "property",
                        &docking.largest,
                    )?,
                })
            })
            .transpose()?,
        trip_acts: entry
            .trip_acts
            .as_ref()
            .map(|acts| {
                let act = |name: &Option<String>| {
                    name.as_ref()
                        .map(|name| book.profiles.find("rules", "profile", name))
                        .transpose()
                };
                Ok::<_, ContentError>(TripActs {
                    arrived: act(&acts.arrived)?,
                    no_way: act(&acts.no_way)?,
                    shut: act(&acts.shut)?,
                    harmed: act(&acts.harmed)?,
                    broken: act(&acts.broken)?,
                })
            })
            .transpose()?
            .unwrap_or_default(),
        ways: entry.ways.as_ref().map(|ways| Ways {
            margin: ways.margin,
            margin_per_size: ways.margin_per_size,
            bulge: ways.bulge,
            skew: ways.skew,
            side: ways.side,
            sweep: ways.sweep.unwrap_or_else(Ways::default_sweep),
        }),
        place_tag_id: entry
            .place
            .as_ref()
            .map(|tag| book.tags.find("rules", "tag", tag))
            .transpose()?,
        handling: Handling {
            acceleration: number(&entry.acceleration)?,
            front_braking: number(&entry.front_braking)?,
            turn: number(&entry.turn)?,
        },
        resistance: value(entry.resistance)?,
        // A percent is ten thousandths.
        reactions: entry
            .reactions
            .iter()
            .map(|&percent| i64::from(percent) * 10)
            .collect(),
        max_intensity: entry.max_intensity,
        max_sensitivity: entry.max_sensitivity,
        turn_keeps: entry.turn_keeps,
        slowest: entry.slowest,
        calm_days: entry.calm_days,
        revive: entry.revive,
        most_lasting: entry.most_lasting,
        days_ratio: entry.days_ratio,
        risk_ratio: entry.risk_ratio,
        author_days: entry.author_days,
        fact_years: entry.fact_years,
        tally_days: entry.tally_days,
        most_strikes: entry.most_strikes,
        effect_packets: entry.effect_packets,
        sorting_days: entry.sorting_days,
        split_share: entry.split_share,
        split_segment: entry.split_segment,
        groups_per_place: entry.groups_per_place,
        merge_gap: entry.merge_gap,
        crowd_curve: entry.crowd_curve.clone(),
        crowd_habit_property_id: entry
            .crowd_habit
            .as_ref()
            .map(|name| book.properties.find("rules", "property", name))
            .transpose()?,
        speed_ratio: entry.speed_ratio,
        arrived: entry.arrived,
        day_factors: entry.day_factors.clone(),
    })
}

/// Makes a checked catalogue of the files, keeping the identifiers of the book. Names written
/// twice are refused by the catalogue, as the two rows then share one identifier.
pub fn compile(file: &File, book: &mut IdBook) -> Result<Catalog, ContentError> {
    let mut rows = Rows::default();
    for entry in &file.property {
        let id = book.properties.give(&entry.name);
        rows.properties.push(property(id, entry)?);
    }
    for (row, entry) in rows.properties.iter_mut().zip(&file.property) {
        row.pacing = pacing(entry, book)?;
    }
    for entry in &file.tag {
        let id = book.tags.give(&entry.name);
        rows.tags.push(Tag {
            id,
            name: entry.name.clone(),
        });
    }
    for entry in &file.profile_type {
        let id = book.types.give(&entry.name);
        let properties = entry
            .properties
            .iter()
            .map(|property| book.properties.find(&entry.name, "property", property))
            .collect::<Result<_, _>>()?;
        rows.types.push(ProfileType {
            id,
            name: entry.name.clone(),
            properties,
        });
    }
    for entry in &file.profile_family {
        rows.families.push(ProfileFamily {
            id: book.families.give(&entry.name),
            type_id: book
                .types
                .find(&entry.name, "profile type", &entry.type_name)?,
            name: entry.name.clone(),
        });
    }
    for entry in &file.trigger {
        rows.triggers.push(acts::trigger(entry, book)?);
    }
    // Profiles named by actions exist before the effects that name them.
    for entry in &file.profile {
        book.profiles.give(&entry.name);
    }
    // Every effect gets its identifier first: one may cancel another written after it.
    for entry in &file.effect {
        book.effects.give(&entry.name);
    }
    for entry in &file.effect {
        rows.effects.push(effect(entry, book)?);
    }
    // Every profile gets its identifier first: a parent may be written after its child.
    for entry in &file.profile {
        book.profiles.give(&entry.name);
    }
    for entry in &file.profile {
        let name = entry.name.as_str();
        let mut values = BTreeMap::new();
        for (property, said) in &entry.values {
            let id = book.properties.find(name, "property", property)?;
            values.insert(id, rule(name, said)?);
        }
        let mut tags = Vec::new();
        for tag in &entry.tags {
            tags.push(ProfileTag {
                tag_id: book.tags.find(name, "tag", &tag.tag)?,
                gesture: tag.gesture,
                visibility: tag.visibility,
            });
        }
        // The order in the file says nothing: two files that differ only by it are the same.
        tags.sort_by_key(|tag| tag.tag_id);
        rows.profiles.push(Profile {
            id: book.profiles.give(name),
            name: entry.name.clone(),
            type_id: book.types.find(name, "profile type", &entry.type_name)?,
            family_id: entry
                .family
                .as_ref()
                .map(|family| book.families.find(name, "profile family", family))
                .transpose()?,
            parent_id: entry
                .parent
                .as_ref()
                .map(|parent| book.profiles.find(name, "profile", parent))
                .transpose()?,
            values,
            tags,
            effects: entry
                .effects
                .iter()
                .map(|effect| book.effects.find(name, "effect", effect))
                .collect::<Result<_, _>>()?,
            aims: entry.aims,
            kept: entry.kept,
            rooms: entry
                .rooms
                .iter()
                .map(|room| {
                    Ok::<_, ContentError>(Room {
                        name: room.name.clone(),
                        profile_id: book.profiles.find(name, "profile", &room.profile)?,
                    })
                })
                .collect::<Result<_, _>>()?,
            trigger_id: entry
                .trigger
                .as_ref()
                .map(|trigger| book.triggers.find(name, "trigger", trigger))
                .transpose()?,
        });
    }
    for entry in &file.link {
        rows.links.push(link(entry, book)?);
    }
    if file.more_rules {
        return Err(ContentError::TwiceRules);
    }
    if let Some(entry) = &file.rules {
        rows.rules = Some(rules(entry, book)?);
    }
    Ok(Catalog::new(rows)?)
}

mod acts;
#[cfg(test)]
mod tests;
