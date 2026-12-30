//! A group whose members stand in two camps splits in two, checked once in a while.

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::Catalog;
use crate::catalog::records::{Property, PropertyKind, Rules};
use crate::id::Id;
use crate::region::Region;
use crate::region::entity::{Entity, EntityEffect};
use crate::region::group::{Group, Part};
use crate::region::packet::{shared_out, split_packets};
use crate::region::push::level;
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

// Writes again under another entity the rows kept for one.
fn copy_rows<K: Ord, V: Clone>(
    rows: &mut BTreeMap<K, V>,
    from: Id<Entity>,
    entity: impl Fn(&K) -> Id<Entity>,
    renamed: impl Fn(&K) -> K,
) {
    let found = rows.iter().filter(|(key, _)| entity(key) == from);
    let copies: Vec<_> = found
        .map(|(key, value)| (renamed(key), value.clone()))
        .collect();
    rows.extend(copies);
}

// What leaves: from one bar, the members of the temperaments below the middle segment.
struct Camp {
    bar: Id<Property>,
    leaving: BTreeSet<i8>,
    members: u32,
}

/// Where the members of a group stand on a bar, against what splits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camps {
    /// How many are far below.
    pub below: u32,
    /// How many are far above.
    pub above: u32,
    /// How many it takes on each side.
    pub needed: u32,
    /// The value they are past, on either side.
    pub bound: Value,
    /// Whether their place already has as many groups as the world allows.
    pub full: bool,
    /// Whether two camps on this bar split a group at all.
    pub splits: bool,
}

impl Camps {
    /// Whether the group splits over this bar at the next check.
    pub fn divided(&self) -> bool {
        self.splits && !self.full && self.below >= self.needed && self.above >= self.needed
    }
}

// The rules, on the days the groups are looked at.
pub(in crate::region) fn checked_today(catalog: &Catalog, now: GameTime) -> Option<&Rules> {
    let rules = catalog.rules().filter(|rules| rules.sorting_days > 0)?;
    let day = now.seconds() / SECONDS_PER_DAY;
    let due = day > 0 && day.is_multiple_of(u64::from(rules.sorting_days));
    due.then_some(rules)
}

impl Region {
    // Splits the groups divided over a bar, on the days the world checks them.
    pub(in crate::region) fn split_groups(&mut self, catalog: &Catalog, now: GameTime) {
        let Some(rules) = checked_today(catalog, now) else {
            return;
        };
        // Found first: a group born today is not looked at before the next check.
        let groups: Vec<_> = self.groups.keys().copied().collect();
        for id in groups {
            // A group on the way, or waiting to leave, stays whole until it arrives.
            if self.trips.contains_key(&id) || self.queued.contains_key(&id) {
                continue;
            }
            if let Some(camp) = self.camp(catalog, rules, id) {
                self.split(catalog, id, &camp, now);
            }
        }
    }

    /// Where the members of a group stand on a bar. None for a number, for one who is not a
    /// group, or in a world that never splits groups.
    pub fn camps(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Option<Camps> {
        let rules = catalog.rules().filter(|rules| rules.sorting_days > 0)?;
        let found = catalog.property(property)?;
        let bar = found.kind != PropertyKind::Number;
        let headcount = self.group(id).filter(|_| bar)?.headcount;
        let (mut below, mut above) = (0, 0);
        for (_, part) in self.parts(id, property) {
            let at = level(rules, part.value);
            if at < -i64::from(rules.split_segment) {
                below += part.count;
            } else if at > i64::from(rules.split_segment) {
                above += part.count;
            }
        }
        let share = u64::from(rules.split_share) * u64::from(headcount);
        let needed = u32::try_from(share.div_ceil(100)).expect("no more than the group");
        // A segment starts at its level: the one before it ends a point short.
        let start = rules.levels.get(usize::from(rules.split_segment))?;
        let bound = start.minus(Value::from_points(1)?);
        let home = self.entities.get(&id)?.lives_in_id;
        let there = self.groups.keys().filter(|other| {
            let other = self.entities.get(other);
            other.is_some_and(|other| other.lives_in_id == home)
        });
        Some(Camps {
            below,
            above,
            needed: needed.max(1),
            bound,
            full: there.count() >= usize::from(rules.groups_per_place),
            splits: found.splits_groups,
        })
    }

    // The first bar that splits groups on which this one is divided.
    fn camp(&self, catalog: &Catalog, rules: &Rules, id: Id<Entity>) -> Option<Camp> {
        let bar = catalog
            .properties()
            .map(|property| property.id)
            .find(|&of| {
                let camps = self.camps(catalog, id, of);
                camps.is_some_and(|camps| camps.divided())
            })?;
        let mut leaving = BTreeSet::new();
        let mut members = 0;
        for (segment, part) in self.parts(id, bar) {
            if level(rules, part.value) < 0 {
                leaving.insert(segment);
                members += part.count;
            }
        }
        Some(Camp {
            bar,
            leaving,
            members,
        })
    }

    // Makes a second group of the members who leave: alike in everything but who they are.
    fn split(&mut self, catalog: &Catalog, id: Id<Entity>, camp: &Camp, now: GameTime) {
        let Some(entity) = self.entities.get(&id) else {
            return;
        };
        let name = entity.name.as_deref().map(|name| self.next_name(name));
        let entity = entity.clone();
        let headcount = self.members(id);
        let parent_id = self.group(id).and_then(|group| group.parent_id);
        self.created += 1;
        let new = Id::new(self.id, self.created);
        self.entities.insert(
            new,
            Entity {
                id: new,
                name,
                born_at: now,
                ..entity
            },
        );
        for (of, members) in [(id, headcount - camp.members), (new, camp.members)] {
            let group = Group {
                headcount: members,
                parent_id,
            };
            self.groups.insert(of, group);
        }

        // On each bar the members who leave are taken: those of the camp on the bar that
        // divides them, and as many of each temperament as of the group on the others.
        let mut taken = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        for property in catalog.properties() {
            let parts: Vec<(i8, Part)> = self.parts(id, property.id).collect();
            if parts.is_empty() {
                continue;
            }
            let leaving: BTreeMap<i8, u32> = if property.id == camp.bar {
                let gone = parts.iter().filter(|(at, _)| camp.leaving.contains(at));
                gone.map(|&(at, part)| (at, part.count)).collect()
            } else {
                let weights = parts.iter().map(|&(at, part)| (at, u64::from(part.count)));
                shared_out(camp.members, weights.collect())
            };
            for &(segment, part) in &parts {
                let gone = leaving.get(&segment).copied().unwrap_or(0);
                let key = (id, property.id, segment);
                if gone < part.count {
                    let count = part.count - gone;
                    self.parts.insert(key, Part { count, ..part });
                } else {
                    self.parts.remove(&key);
                }
                if gone > 0 {
                    let count = gone;
                    self.parts
                        .insert((new, property.id, segment), Part { count, ..part });
                }
            }
            let held = parts.iter().map(|&(at, part)| (at, part.count));
            sizes.insert(property.id, held.collect::<BTreeMap<_, _>>());
            taken.insert(property.id, leaving);
        }

        self.copy_to(id, new);
        // What shocks have left of it goes with both halves, and where it stopped.
        if let Some(damage) = self.damaged.get(&id).copied() {
            self.damaged.insert(new, damage);
        }
        let effects: Vec<_> = self
            .effects
            .range((id, Id::from_bits(0))..=(id, Id::from_bits(u64::MAX)))
            .map(|(&(_, effect), put)| (effect, put.clone()))
            .collect();
        for (effect, put) in effects {
            if put.packets.is_empty() {
                self.effects.insert((new, effect), put);
                continue;
            }
            let (kept, gone) =
                split_packets(&put.packets, &sizes, &taken, (camp.members, headcount));
            for (of, packets) in [(id, kept), (new, gone)] {
                // No packet left is nobody, never all of them.
                if packets.is_empty() {
                    self.effects.remove(&(of, effect));
                } else {
                    let put = EntityEffect {
                        packets,
                        ..put.clone()
                    };
                    self.effects.insert((of, effect), put);
                }
            }
        }
        // Who does an act is counted again on each.
        self.turnouts.retain(|&(_, of), _| of != id);
        self.saved = false;
    }

    // What the members keep when they leave: who they are and what they got used to.
    fn copy_to(&mut self, from: Id<Entity>, to: Id<Entity>) {
        copy_rows(&mut self.values, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.remembered, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.profiles, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.tags, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.causes, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.swings, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(&mut self.habits, from, |key| key.0, |&(_, of)| (to, of));
        copy_rows(
            &mut self.act_habits,
            from,
            |key| key.0,
            |&(_, act, of)| (to, act, of),
        );
        copy_rows(&mut self.waits, from, |key| key.1, |&(act, _)| (act, to));
    }

    // The name of a group that splits off: the same with the first number that is free.
    fn next_name(&self, name: &str) -> String {
        let stem = name
            .rsplit_once(" (")
            .filter(|(_, rest)| {
                let number = rest.strip_suffix(')');
                number.is_some_and(|number| number.parse::<u32>().is_ok())
            })
            .map_or(name, |(stem, _)| stem);
        let taken: BTreeSet<_> = self
            .entities
            .values()
            .filter_map(|entity| entity.name.as_deref())
            .collect();
        let mut number = 2_u32;
        loop {
            let next = format!("{stem} ({number})");
            if !taken.contains(next.as_str()) {
                return next;
            }
            number += 1;
        }
    }
}

#[cfg(test)]
mod tests;
