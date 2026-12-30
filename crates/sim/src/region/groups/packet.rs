//! An effect held by a part of a group. Its members are kept in packets that end together, no
//! more of them than the world says: those given it within the same stretch of its duration.

use std::borrow::Cow;
use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::catalog::Catalog;
use crate::catalog::records::{Effect, Property};
use crate::id::Id;
use crate::region::crowd::Turnout;
use crate::region::effects::{self, ALL_MEMBERS, ActiveEffect};
use crate::region::entity::{Entity, EntityEffect, Packet};
use crate::region::{EntityError, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};

impl Region {
    /// Puts an effect on that many members of a group, drawn from the whole of it, from `now`
    /// for as long as it lasts. All of the group, or anything else than a group, is given it as
    /// a whole. Those who had it already start it over; the others of those who had it keep
    /// their end, at most cut to the end of its stretch when all had it.
    pub fn put_effect(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        effect: Id<Effect>,
        members: Option<u32>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let who = members.map(|members| Who {
            members,
            of: None,
            parts: BTreeMap::new(),
        });
        self.put_on(catalog, id, effect, who, now)
    }

    // The same, for those of a group who did an act: as many of each temperament as did it.
    pub(in crate::region) fn put_effect_on(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        effect: Id<Effect>,
        turnout: Option<&Turnout>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let who = turnout.map(|turnout| {
            let members = turnout.members();
            let uneven = turnout.uneven().filter(|&(of, _)| {
                let mut parts = self.parts(id, of);
                parts.next().is_some()
            });
            let Some((of, shares)) = uneven else {
                return Who {
                    members,
                    of: None,
                    parts: BTreeMap::new(),
                };
            };
            let weights = self.parts(id, of).map(|(segment, part)| {
                let share = shares.get(&segment).copied().unwrap_or(0);
                (segment, u64::from(part.count) * u64::from(share))
            });
            Who {
                members,
                of: Some(of),
                parts: shared_out(members, weights.collect()),
            }
        });
        self.put_on(catalog, id, effect, who, now)
    }

    fn put_on(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        effect: Id<Effect>,
        who: Option<Who>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let headcount = self.members(id);
        let Some(mut who) = who.filter(|who| who.members < headcount) else {
            return self.add_effect(catalog, id, effect, now);
        };
        self.entity(id)?;
        let row = catalog
            .effect(effect)
            .ok_or(EntityError::UnknownEffect(effect))?;
        if who.members == 0 {
            return Ok(());
        }
        let stretch = stretch(catalog, row);
        let window = |at: GameTime| stretch.map(|stretch| at.seconds() / stretch);
        let end = |since: GameTime| end(catalog, row, since);

        let had = self.effects.remove(&(id, effect));
        let mut kept = had.map_or_else(Vec::new, |had| {
            self.packets_of(catalog, row, had, headcount)
        });
        // Once some are told by a temperament, all are, those given it now as well: a segment
        // then never holds more of them than it has members.
        let told = who
            .of
            .or_else(|| kept.iter().rev().find_map(|packet| packet.of));
        let mut sizes = BTreeMap::new();
        if let Some(of) = told {
            let parts = self.parts(id, of);
            sizes.extend(parts.map(|(segment, part)| (segment, part.count)));
            tell_apart(&mut kept, of, &sizes);
            if who.of.is_none() {
                who.of = Some(of);
                who.parts = shared_out(who.members, weights(&sizes));
            }
        }
        // Counted on, so that putting it again the same day draws anew.
        self.created += 1;
        let drawn = self.created;
        let draw = |segment: i8| draw((id, effect, now), segment, drawn);
        take_out(&mut kept, &who, &sizes, headcount, draw);
        let new = Packet {
            members: who.members,
            since: now,
            until: end(now),
            of: who.of,
            parts: who.parts,
        };
        if let Some(last) = kept.last_mut()
            && window(last.since) == window(now)
        {
            last.members += new.members;
            for (segment, count) in new.parts {
                *last.parts.entry(segment).or_default() += count;
            }
            last.of = new.of;
        } else {
            kept.push(new);
        }
        let put = EntityEffect {
            since: now,
            until: kept.iter().map(|packet| packet.until).max().flatten(),
            by_id: None,
            packets: kept,
        };
        self.effects.insert((id, effect), put);
        self.saved = false;
        Ok(())
    }

    // The members who have an effect, in packets: one for all when the whole group has it.
    pub(in crate::region) fn packets_of(
        &self,
        catalog: &Catalog,
        row: &Effect,
        put: EntityEffect,
        headcount: u32,
    ) -> Vec<Packet> {
        if !put.packets.is_empty() {
            return put.packets;
        }
        let until = put
            .until
            .map(|until| end(catalog, row, put.since).map_or(until, |end| end.min(until)));
        vec![Packet {
            members: headcount,
            since: put.since,
            until,
            of: None,
            parts: BTreeMap::new(),
        }]
    }

    // The effects of a group as the members of one segment of a bar have them: an effect held
    // in part may be held by more of one temperament than of another.
    pub(in crate::region) fn on_part<'a>(
        &self,
        catalog: &Catalog,
        on_entity: &'a [ActiveEffect],
        id: Id<Entity>,
        property: Id<Property>,
        segment: i8,
    ) -> Cow<'a, [ActiveEffect]> {
        if on_entity.iter().all(|active| active.held == ALL_MEMBERS) {
            return Cow::Borrowed(on_entity);
        }
        let mut on_part = on_entity.to_vec();
        for active in &mut on_part {
            if active.held < ALL_MEMBERS
                && let Some(put) = self.effects.get(&(id, active.effect))
            {
                active.held = self.held_share(id, put, Some((property, segment)));
            }
        }
        on_part.retain(|active| active.held > 0);
        effects::rank_as_held(catalog, &mut on_part);
        Cow::Owned(on_part)
    }

    // Forgets who is who on a bar whose members are spread anew.
    pub(in crate::region) fn forget_temperaments(
        &mut self,
        id: Id<Entity>,
        property: Id<Property>,
    ) {
        let on_group = self.effects.iter_mut().filter(|((of, _), _)| *of == id);
        let packets = on_group.flat_map(|(_, put)| &mut put.packets);
        for packet in packets.filter(|packet| packet.of == Some(property)) {
            packet.of = None;
            packet.parts.clear();
        }
    }

    /// Takes away the effects whose time is over at `now`.
    pub fn end_effects(&mut self, now: GameTime) {
        let over = |until: Option<GameTime>| until.is_some_and(|until| until <= now);
        let mut ended = false;
        self.effects.retain(|_, put| {
            if put.packets.is_empty() {
                ended |= over(put.until);
                return !over(put.until);
            }
            let before = put.packets.len();
            put.packets.retain(|packet| !over(packet.until));
            ended |= before != put.packets.len();
            !put.packets.is_empty()
        });
        self.saved &= !ended;
    }

    // The share of the members of an entity, or of those of one segment of a bar, that an
    // effect put on it is held by, in millionths.
    pub(in crate::region) fn held_share(
        &self,
        id: Id<Entity>,
        put: &EntityEffect,
        part: Option<(Id<Property>, i8)>,
    ) -> u32 {
        if put.packets.is_empty() {
            return ALL_MEMBERS;
        }
        let headcount = u64::from(self.members(id));
        let size = part.and_then(|(property, segment)| {
            let part = self.parts.get(&(id, property, segment))?;
            Some((property, segment, u64::from(part.count)))
        });
        let share = |packet: &Packet| {
            let all = u64::from(ALL_MEMBERS);
            match size {
                Some((property, segment, size)) if packet.of == Some(property) => {
                    let members = packet.parts.get(&segment).copied().unwrap_or(0);
                    u64::from(members) * all / size
                }
                _ => u64::from(packet.members) * all / headcount,
            }
        };
        let share: u64 = put.packets.iter().map(share).sum();
        u32::try_from(share).map_or(ALL_MEMBERS, |share| share.min(ALL_MEMBERS))
    }
}

// The stretch of days whose members end together: the duration shared out among the packets the
// world allows. What never ends needs only one.
fn stretch(catalog: &Catalog, row: &Effect) -> Option<u64> {
    let packets = catalog.rules().map_or(1, |rules| rules.effect_packets);
    row.duration.map(|duration| {
        let each = duration.div_ceil(u64::from(packets.max(1)));
        let days = each.div_ceil(SECONDS_PER_DAY).max(1) * SECONDS_PER_DAY;
        days.min(duration.max(1))
    })
}

// A packet ends a duration after its stretch begins, however late in it its members came: so no
// more packets than allowed are ever alive.
fn end(catalog: &Catalog, row: &Effect, since: GameTime) -> Option<GameTime> {
    let (duration, stretch) = row.duration.zip(stretch(catalog, row))?;
    let start = GameTime::from_seconds(since.seconds() / stretch * stretch);
    Some(start.after(duration))
}

// Tells packets apart by the segments of a bar, as the members who have them are spread on it.
pub(in crate::region) fn told_by(
    packets: &mut [Packet],
    of: Id<Property>,
    sizes: &BTreeMap<i8, u32>,
) {
    tell_apart(packets, of, sizes);
}

// The packets of two groups that become one: those of one stretch of days make one. All are told
// apart by the same bar, or none.
pub(in crate::region) fn joined(
    catalog: &Catalog,
    row: &Effect,
    mut packets: Vec<Packet>,
) -> Vec<Packet> {
    packets.sort_by_key(|packet| packet.since);
    let stretch = stretch(catalog, row);
    let window = |at: GameTime| stretch.map(|stretch| at.seconds() / stretch);
    let mut out: Vec<Packet> = Vec::new();
    for packet in packets {
        match out.last_mut() {
            Some(last)
                if window(last.since) == window(packet.since)
                    && last.until == packet.until
                    && last.of == packet.of =>
            {
                last.members += packet.members;
                for (segment, count) in packet.parts {
                    *last.parts.entry(segment).or_default() += count;
                }
            }
            _ => out.push(packet),
        }
    }
    out
}

// Those of a group given an effect: how many, and of which temperaments on a bar if not drawn
// from the whole of it.
struct Who {
    members: u32,
    of: Option<Id<Property>>,
    parts: BTreeMap<i8, u32>,
}

// The packets of a group that splits, of those who stay and of those who leave: `taken` says how
// many of each temperament leave on each bar, `leaving` how many of the whole group.
pub(in crate::region) fn split_packets(
    packets: &[Packet],
    sizes: &BTreeMap<Id<Property>, BTreeMap<i8, u32>>,
    taken: &BTreeMap<Id<Property>, BTreeMap<i8, u32>>,
    (leaving, headcount): (u32, u32),
) -> (Vec<Packet>, Vec<Packet>) {
    // Counted over the packets together, so that neither side holds more than it has.
    let share = |had: u64, given: u32, among: u32| had * u64::from(given) / u64::from(among.max(1));
    let part = |had: &mut u64, count: u32, given: u32, among: u32| {
        let before = share(*had, given, among);
        *had += u64::from(count);
        let gone = share(*had, given, among) - before;
        u32::try_from(gone).expect("no more than the packet")
    };
    let (mut kept, mut gone) = (Vec::new(), Vec::new());
    let mut all = 0;
    let mut by_segment: BTreeMap<(Id<Property>, i8), u64> = BTreeMap::new();
    for packet in packets {
        let (mut stays, mut leaves) = (packet.clone(), packet.clone());
        if let Some(of) = packet.of
            && let Some(bar) = sizes.get(&of)
        {
            leaves.parts.clear();
            for (&segment, &count) in &packet.parts {
                let among = bar.get(&segment).copied().unwrap_or(0);
                let given = taken[&of].get(&segment).copied().unwrap_or(0);
                let had = by_segment.entry((of, segment)).or_default();
                let out = part(had, count, given, among);
                if out > 0 {
                    leaves.parts.insert(segment, out);
                }
                stays.parts.insert(segment, count - out);
            }
            stays.parts.retain(|_, count| *count > 0);
            leaves.members = leaves.parts.values().sum();
        } else {
            leaves.members = part(&mut all, packet.members, leaving, headcount);
        }
        stays.members = packet.members - leaves.members;
        if stays.members > 0 {
            kept.push(stays);
        }
        if leaves.members > 0 {
            gone.push(leaves);
        }
    }
    (kept, gone)
}

// That many members shared out as the weights say, none lost or made up.
pub(in crate::region) fn shared_out(members: u32, weights: Vec<(i8, u64)>) -> BTreeMap<i8, u32> {
    let whole: u64 = weights.iter().map(|&(_, weight)| weight).sum();
    let (mut before, mut placed) = (0, 0);
    let mut out = BTreeMap::new();
    for (segment, weight) in weights {
        before += u128::from(weight);
        let until = (before * u128::from(members)).checked_div(u128::from(whole));
        let until = u32::try_from(until.unwrap_or(0)).expect("no more than the members");
        if until > placed {
            out.insert(segment, until - placed);
        }
        placed = until;
    }
    out
}

fn weights(sizes: &BTreeMap<i8, u32>) -> Vec<(i8, u64)> {
    let weight = |(&segment, &size): (&i8, &u32)| (segment, u64::from(size));
    sizes.iter().map(weight).collect()
}

// Tells the members of the packets apart by the segments of a bar: those not told by it yet are
// shared over the members of each segment the others have left.
fn tell_apart(packets: &mut [Packet], of: Id<Property>, sizes: &BTreeMap<i8, u32>) {
    let mut room = sizes.clone();
    let take = |room: &mut BTreeMap<i8, u32>, parts: &BTreeMap<i8, u32>| {
        for (segment, count) in parts {
            if let Some(left) = room.get_mut(segment) {
                *left = left.saturating_sub(*count);
            }
        }
    };
    for packet in packets.iter().filter(|packet| packet.of == Some(of)) {
        take(&mut room, &packet.parts);
    }
    for packet in packets.iter_mut().filter(|packet| packet.of != Some(of)) {
        packet.parts = shared_out(packet.members, weights(&room));
        packet.of = Some(of);
        take(&mut room, &packet.parts);
    }
}

// Those given an effect anew leave the packets they were in: of those of each packet, as many
// as of the whole group, or of each temperament when they are told apart. The part of a member
// this comes to is drawn, so that over time it is right: always rounded up, a few given it would
// never gather, and always down, none who had it would ever be given it again. The draw shifts
// the count over the packets together, so that no more than there are ever have the effect.
fn take_out(
    packets: &mut Vec<Packet>,
    who: &Who,
    sizes: &BTreeMap<i8, u32>,
    headcount: u32,
    draw: impl Fn(i8) -> u64,
) {
    let leaving = |(before, after): (u64, u64), given: u32, among: u32, shift: u64| {
        let share =
            |had: u64| (had.min(u64::from(among)) * u64::from(given) + shift) / u64::from(among);
        u32::try_from(share(after) - share(before)).expect("no more than the packet")
    };
    if who.of.is_some() {
        for (&segment, &size) in sizes {
            let given = who.parts.get(&segment).copied().unwrap_or(0);
            let shift = draw(segment) % u64::from(size.max(1));
            let mut before = 0;
            for packet in packets.iter_mut() {
                let Some(had) = packet.parts.get_mut(&segment) else {
                    continue;
                };
                let after = before + u64::from(*had);
                let out = leaving((before, after), given, size, shift);
                *had -= out;
                packet.members = packet.members.saturating_sub(out);
                before = after;
            }
        }
    } else {
        let shift = draw(0) % u64::from(headcount.max(1));
        let mut before = 0;
        for packet in packets.iter_mut() {
            let after = before + u64::from(packet.members);
            let out = leaving((before, after), who.members, headcount, shift);
            packet.members -= out;
            before = after;
        }
    }
    for packet in packets.iter_mut() {
        packet.parts.retain(|_, members| *members > 0);
    }
    packets.retain(|packet| packet.members > 0);
}

// A number that looks drawn by chance and is the same at each replay.
fn draw((id, effect, now): (Id<Entity>, Id<Effect>, GameTime), segment: i8, drawn: u64) -> u64 {
    let mut hash = Sha256::new();
    for part in [
        id.bits(),
        effect.bits(),
        now.seconds(),
        u64::from(segment.cast_unsigned()),
        drawn,
    ] {
        hash.update(part.to_le_bytes());
    }
    let mut first = [0; 8];
    first.copy_from_slice(&hash.finalize()[..8]);
    u64::from_le_bytes(first)
}

#[cfg(test)]
mod tests;
