//! Trips: what has left a place is nowhere until it arrives. Whatever is aboard comes along,
//! as it stays where it is inside the traveller.

use crate::time::LONGEST;
use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::Profile;
use crate::id::Id;
use crate::region::danger::draw;
use crate::region::entity::Entity;
use crate::region::motion::Phases;
use crate::region::path::{Leg, distance};
use crate::region::route::{Route, Stage, Travel};
use crate::region::{EntityError, Position, Region, Within};
use crate::time::GameTime;
use crate::world::Hazard;

/// A trip under way. It is forgotten on arrival. One whose date has passed waits at a door
/// that was shut on the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// The place it left, if it was in one; after turning back, the door it turned from.
    pub from_id: Option<Id<Entity>>,
    /// Whether it flies through space, and so through the zones: a way of its own length or
    /// time does not.
    pub space: bool,
    /// Whether it is going back the way it came, which then lets it through whatever it says.
    pub back: bool,
    /// Where the traveller is going.
    pub to_id: Id<Entity>,
    /// When it left.
    pub departs: GameTime,
    /// When it gets there.
    pub arrives: GameTime,
    /// Where it left from.
    pub from: Position,
    /// Where the destination will be when it arrives.
    pub toward: Position,
    /// The points it goes through where zones curve or slow its way; a straight line without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<Leg>,
    /// How it pushes and brakes, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
    /// The stages of a trip that changes mode on the way; its legs and phases are in them then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<Stage>,
    /// What the way it takes risks, drawn once it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hazard: Option<Hazard>,
}

impl Trip {
    /// Every point its way goes through, its ends included, each with when it is there.
    pub fn way(&self) -> Vec<(GameTime, Position)> {
        // The legs are written at full speed, so pushing and braking move their dates.
        let when = |leg: &Leg, phases: Option<Phases>| {
            phases.map_or(leg.after, |phases| phases.seconds_at(leg.after))
        };
        let mut points = vec![(self.departs, self.from)];
        if self.stages.is_empty() {
            let legs = self.legs.iter();
            points.extend(legs.map(|leg| (self.departs.after(when(leg, self.phases)), leg.at)));
        }
        for stage in &self.stages {
            let start = self.departs.after(stage.after);
            points.push((start, stage.from));
            let legs = stage.legs.iter();
            points.extend(legs.map(|leg| (start.after(when(leg, stage.phases)), leg.at)));
            points.push((start.after(stage.seconds), stage.toward));
        }
        points.push((self.arrives, self.toward));
        points
    }

    // What the danger of zones is multiplied by where it is at that date.
    pub(in crate::region) fn danger(&self, at: GameTime) -> u8 {
        let gone = at.seconds().saturating_sub(self.departs.seconds());
        let started = self.stages.iter().rev().find(|stage| stage.after <= gone);
        // Once arrived, it flies no more: waiting is as in the ordinary way.
        let under = started.filter(|stage| gone < stage.after.saturating_add(stage.seconds));
        under.map_or(1, |stage| stage.danger)
    }

    // The seconds between two dates during which its shield is not up: in the stages that lower
    // it, and for the time it then takes to come up.
    pub(in crate::region) fn down_within(&self, [from, to]: [GameTime; 2], raise: u64) -> u64 {
        // Counted once where the time to come up runs into the next stage.
        let mut counted = from.seconds();
        let mut down = 0;
        for stage in self.stages.iter().filter(|stage| stage.lowered) {
            let start = self.departs.after(stage.after).seconds();
            let end = start.saturating_add(stage.seconds).saturating_add(raise);
            let (start, end) = (start.max(counted), end.min(to.seconds()));
            down += end.saturating_sub(start);
            counted = counted.max(end);
        }
        down
    }

    pub(in crate::region) fn position(&self, at: GameTime) -> Position {
        let gone = at.seconds().saturating_sub(self.departs.seconds());
        let started = self.stages.iter().rev().find(|stage| stage.after <= gone);
        if let Some(stage) = started {
            let ends = [stage.from, stage.toward];
            let since = gone - stage.after;
            return along(ends, &stage.legs, stage.phases, stage.seconds, since);
        }
        let whole = self.arrives.seconds() - self.departs.seconds();
        let ends = [self.from, self.toward];
        along(ends, &self.legs, self.phases, whole, gone)
    }
}

// Along the legs when there are some, at a steady pace between two points.
fn along(
    [from, toward]: [Position; 2],
    legs: &[Leg],
    phases: Option<Phases>,
    mut whole_way: u64,
    mut gone: u64,
) -> Position {
    // Counted in thousandths of a second, so that it does not move by leaps.
    let mut scale = 1;
    // The legs are written at full speed: what pushes and brakes is behind that.
    if let Some(phases) = phases {
        scale = 1_000;
        gone = phases.at_full_speed(gone);
        whole_way = phases.cruise().saturating_mul(scale);
    }
    let mut last = Leg { after: 0, at: from };
    let end = Leg {
        after: whole_way / scale,
        at: toward,
    };
    let next = legs.iter().copied().find(|leg| {
        let ahead = leg.after.saturating_mul(scale) > gone;
        if !ahead {
            last = *leg;
        }
        ahead
    });
    let next = next.unwrap_or(end);
    let after = |leg: Leg| leg.after.saturating_mul(scale);
    let whole = i128::from(after(next).saturating_sub(after(last)));
    let part = i128::from(gone.saturating_sub(after(last))).min(whole);
    let between = |from: i64, to: i64| {
        let gap = i128::from(to) - i128::from(from);
        let done = (gap * part).checked_div(whole).unwrap_or(gap);
        i64::try_from(i128::from(from) + done).expect("between two positions")
    };
    Position {
        x: between(last.at.x, next.at.x),
        y: between(last.at.y, next.at.y),
    }
}

mod wait;

pub(in crate::region) use wait::Queued;

impl Region {
    /// The trip an entity is on, if it is on one.
    pub fn trip(&self, id: Id<Entity>) -> Option<&Trip> {
        self.trips.get(&id)
    }

    /// Sends an entity to a place, from `now`, at its own speed. It goes round the zones whose
    /// risk is past what is accepted. Returns when it arrives or, when the way is full and it
    /// waits at its door, when its turn comes.
    pub fn set_out(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<GameTime, EntityError> {
        self.depart(catalog, id, to, now, false)
    }

    /// The same, ordered to cross whatever can be crossed, at its own risk.
    pub fn set_out_across(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<GameTime, EntityError> {
        self.depart(catalog, id, to, now, true)
    }

    // Noted now, done with the other acts of the next beat.
    pub(in crate::region) fn note(&mut self, act: Option<Id<Profile>>, actor: Id<Entity>) {
        if let Some(act) = act {
            self.pending.push((act, actor, None, None));
            self.saved = false;
        }
    }

    // Who is turned away is noted as such, and stays.
    fn depart(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
        cross: bool,
    ) -> Result<GameTime, EntityError> {
        let left = self.leave(catalog, id, to, now, (cross, false));
        self.turned_away(catalog, id, left)
    }

    fn turned_away(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        left: Result<GameTime, EntityError>,
    ) -> Result<GameTime, EntityError> {
        let acts = catalog
            .rules()
            .map(|rules| rules.trip_acts)
            .unwrap_or_default();
        match &left {
            Err(EntityError::NoWay(_)) => self.note(acts.no_way, id),
            Err(EntityError::Shut(_) | EntityError::WrongSize(_)) => self.note(acts.shut, id),
            _ => {}
        }
        left
    }

    fn leave(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
        // Whether it is ordered across, and whether its turn at the way has come.
        (cross, turn_come): (bool, bool),
    ) -> Result<GameTime, EntityError> {
        let entity = self.entity(id)?;
        if entity.ended_at.is_some() {
            return Err(EntityError::Ended(id));
        }
        self.check_sound(id)?;
        let located = entity.located_in_id;
        // Set out for what is no place, one heads for its first room, and its access counts.
        let asked = to;
        let to = self.room(catalog, id, to)?;
        let trip = self.trips.get(&id).cloned();
        if trip.as_ref().is_some_and(|trip| now < trip.arrives) {
            return Err(EntityError::Travelling(id));
        }
        // What waits at a shut door only turns back, by the way it came. Turning round a second
        // time is setting out again: the way is asked.
        let (from_id, back) = match &trip {
            Some(trip) if trip.from_id != Some(to) => return Err(EntityError::Travelling(id)),
            Some(trip) => (Some(trip.to_id), !trip.back),
            None if located == Some(to) => return Err(EntityError::AlreadyThere(id)),
            None => (located, false),
        };
        // What was asked for and the room headed to both say what they take. One that turns
        // back goes where it already was.
        if !back && !(self.fits(catalog, id, asked)? && self.fits(catalog, id, to)?) {
            return Err(EntityError::WrongSize(id));
        }
        let way = from_id.and_then(|from| self.way(from, to)).copied();
        self.check_within(Within::Location, id, Some(to))?;
        self.check_anchor(id, to)?;
        // The door it waits at lets it out: it was never inside.
        if let Some(shut) = self.barred(catalog, id, from_id, to, trip.is_none(), !back)? {
            return Err(EntityError::Shut(shut));
        }
        let way = way.unwrap_or_default();
        // At a full way it waits at the door, and all is asked again when its turn comes.
        let line = from_id.zip(way.flow).filter(|_| !turn_come);
        if let Some((from, flow)) = line {
            let order = Queued {
                from,
                to,
                cross,
                until: None,
            };
            if let Some(turn) = self.join_line(catalog, id, order, flow, now)? {
                return Ok(turn);
            }
        }
        let departs = now;
        let from = self.position(id, departs)?;
        let space = way.seconds.is_none() && way.metres.is_none();
        let mut legs = Vec::new();
        let mut phases = None;
        let mut stages = Vec::new();
        let lasting = match (way.seconds, way.metres) {
            (Some(seconds), _) => seconds,
            (None, Some(metres)) => {
                let (seconds, under) = self.motion(catalog, id)?.plan(metres);
                phases = under;
                seconds
            }
            (None, None) => {
                let travel = self.travel(catalog, id, cross, departs)?;
                let (seconds, planned) = self.lasting(&travel, from, to, departs)?;
                let arrives = departs.after(seconds);
                let route = match planned {
                    Some(route) => Some(route),
                    None => {
                        let toward = self.position(to, arrives)?;
                        self.route(&travel, [from, toward], [departs, arrives])?
                    }
                };
                stages = route.ok_or(EntityError::NoWay(id))?.stages;
                // One stage is the trip itself, unless its mode says more of it.
                if stages.len() == 1 && stages[0].danger == 1 && !stages[0].lowered {
                    let only = stages.remove(0);
                    (legs, phases) = (only.legs, only.phases);
                }
                seconds
            }
        };
        let arrives = departs.after(lasting.min(LONGEST));
        let trip = Trip {
            from_id,
            space,
            back,
            to_id: to,
            departs,
            arrives,
            from,
            toward: self.position(to, arrives)?,
            legs,
            phases,
            stages,
            hazard: way.hazard,
        };
        // Setting out, it waits for nothing else.
        self.give_up(id);
        self.orbits.remove(&id);
        self.entity_mut(id)?.located_in_id = None;
        self.departed.insert(id);
        self.trips.insert(id, trip);
        self.saved = false;
        Ok(arrives)
    }

    // The destination moves on while one is on the way: the first second by which a straight
    // line at that speed reaches where it then is (the first one, for a slower destination), found
    // by doubling, then halving. With it, the way to that date when it is already planned.
    fn lasting(
        &self,
        travel: &Travel,
        from: Position,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<(u64, Option<Route>), EntityError> {
        let met = &travel.met;
        let reached = |seconds: u64| {
            let dates = [now, now.after(seconds)];
            let toward = self.position(to, dates[1])?;
            let Some(route) = self.route(travel, [from, toward], dates)? else {
                return Ok(false);
            };
            // There early, it waits for its destination: no zone may come over it meanwhile.
            let wait = [now.after(route.seconds.min(seconds)), dates[1]];
            let rests = met.is_empty() || self.rests(met, toward, wait)?;
            Ok::<_, EntityError>(route.seconds <= seconds && rests)
        };
        // Already there, as between two places of one planet: however it moves since.
        if reached(0)? {
            return Ok((0, None));
        }
        // Doubled from the straight line of the day, and no farther than sixty-four times it:
        // past that, nothing gets through, and looking longer costs too much.
        let straight = travel
            .normal
            .plan(distance(from, self.position(to, now)?))
            .0
            .max(1);
        let limit = straight.saturating_mul(1 << 6).min(LONGEST);
        // A captain's way costs far more to plan than a curve: the date is aimed, not searched.
        if travel.draws()
            && let Some((seconds, route)) =
                self.aimed(travel, from, to, now, straight.min(limit))?
        {
            return Ok((seconds, Some(route)));
        }
        let mut high = straight.min(limit);
        let mut found = reached(high)?;
        while !found && high < limit {
            high = high.saturating_mul(2).min(limit);
            found = reached(high)?;
        }
        if !found {
            return Err(EntityError::NoWay(to));
        }
        let mut low = 0;
        while low < high {
            let middle = low + (high - low) / 2;
            if reached(middle)? {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        Ok((high, None))
    }

    // Plans towards where the destination is at a date, takes the date the way then asks for,
    // and again. Settles fast on a destination slower than the traveller; none when it does
    // not, for the search to take over.
    fn aimed(
        &self,
        travel: &Travel,
        from: Position,
        to: Id<Entity>,
        now: GameTime,
        first: u64,
    ) -> Result<Option<(u64, Route)>, EntityError> {
        // The most seconds of waiting at the destination not worth planning again, and never
        // more than this part of the flight.
        const LONGEST_WAIT: u64 = 3_600;
        const PART: u64 = 100;
        const AIMS: u32 = 8;
        let mut seconds = first;
        for aim in 0..AIMS {
            let dates = [now, now.after(seconds)];
            let toward = self.position(to, dates[1])?;
            let Some(route) = self.route(travel, [from, toward], dates)? else {
                return Ok(None);
            };
            let near = (route.seconds / PART).min(LONGEST_WAIT);
            if route.seconds <= seconds && seconds - route.seconds <= near {
                let wait = [now.after(route.seconds), dates[1]];
                let rests = travel.met.is_empty() || self.rests(&travel.met, toward, wait)?;
                return Ok(rests.then_some((seconds, route)));
            }
            // What the way asks for, which a place that stays then meets to the second. Still
            // short after that, a little over, not to be short by the last metres again.
            let over = if aim < 2 { 0 } else { near / 4 };
            seconds = route.seconds.saturating_add(over).min(LONGEST);
        }
        Ok(None)
    }

    // Ends the trips due by that date, the first to arrive first.
    pub(in crate::region) fn arrive_until(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        let due = self.trips.iter().filter(|(_, trip)| trip.arrives <= now);
        let mut due: Vec<_> = due.map(|(&id, trip)| (trip.arrives, id)).collect();
        due.sort_unstable();
        for (_, id) in due {
            self.arrive(catalog, id, now, seed)?;
        }
        Ok(())
    }

    // Shut since it left, the door keeps it waiting: the next beat tries again.
    fn arrive(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        let Some(trip) = self.trips.get(&id).cloned() else {
            return Ok(());
        };
        if self
            .barred(catalog, id, trip.from_id, trip.to_id, false, !trip.back)?
            .is_some()
        {
            return Ok(());
        }
        self.trips.remove(&id);
        self.entity_mut(id)?.located_in_id = Some(trip.to_id);
        self.saved = false;
        self.note(
            catalog.rules().and_then(|rules| rules.trip_acts.arrived),
            id,
        );
        // What the way did to it and to all aboard, drawn once for the trip.
        if let Some(hazard) = trip.hazard
            && catalog.effect(hazard.effect_id).is_some()
            && draw([seed, id.bits(), 0, 0, trip.departs.seconds()]) % 100
                < u64::from(hazard.chance)
        {
            self.note(catalog.rules().and_then(|rules| rules.trip_acts.harmed), id);
            for aboard in self.aboard(id) {
                self.add_effect(catalog, aboard, hazard.effect_id, now)?;
            }
        }
        Ok(())
    }

    // What is under way can neither be moved by hand nor set out again.
    pub(in crate::region) fn check_still(&self, id: Id<Entity>) -> Result<(), EntityError> {
        if self.trips.contains_key(&id) {
            return Err(EntityError::Travelling(id));
        }
        Ok(())
    }
}

// In whole seconds, the started one counted.
pub(crate) fn duration(metres: u64, speed: u64) -> u64 {
    let seconds = (u128::from(metres) * 3_600).div_ceil(u128::from(speed));
    u64::try_from(seconds).unwrap_or(u64::MAX)
}
