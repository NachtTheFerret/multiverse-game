//! Carriers: each day, a docked ship looks at what goods cost here and there, as far as the news
//! tells, and goes where it earns the most for its time. The farther a place, the older its news.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use super::{Economy, Property, SPARES};
use crate::ledger::{GoodId, Quantity};
use crate::matter::ship::State;
use crate::matter::trip;
use crate::matter::{Matter, PlaceId, Plan, ShipId};

// Distance news travels in a day, and how many days of it are kept.
const NEWS_SPEED: u64 = 1_000;
const NEWS_KEPT: usize = 16;
// Speed used to compare ways: only their ratios matter.
const PACE: u64 = 100;

// What a place said of a good on a day.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Report {
    // The going price.
    pub(super) price: u64,
    // How much was left to buy.
    pub(super) stock: u64,
}

// The reports of the last days, newest first.
pub(super) type News = VecDeque<BTreeMap<(PlaceId, GoodId), Report>>;

// A trip a ship has in mind: buy a good somewhere, sell it elsewhere.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Course {
    pub(super) source: PlaceId,
    pub(super) destination: PlaceId,
    pub(super) good: GoodId,
    // The most it pays for one unit: less than it hopes to sell it for.
    pub(super) limit: u64,
}

impl Economy {
    // What `here` knows of a good of a place: its report as old as the way there.
    fn known(&self, matter: &Matter, here: PlaceId, place: PlaceId, good: GoodId) -> Report {
        let way = matter
            .place_position(here)
            .distance(matter.place_position(place));
        let age = usize::try_from(way / NEWS_SPEED).unwrap_or(NEWS_KEPT);
        let day = self.news.get(age).or_else(|| self.news.back());
        let report = day.and_then(|reports| reports.get(&(place, good)));
        report.copied().unwrap_or(Report {
            price: self.prices[good.index()].units(),
            stock: 0,
        })
    }

    // Before the market: each idle ship at a quay chooses a course.
    pub(crate) fn steer(&mut self, matter: &Matter) {
        for at in 0..self.firms.len() {
            let firm = &self.firms[at];
            let Property::Ship(ship) = firm.property else {
                continue;
            };
            let State::Docked(here) = matter.ships()[ship.index()].state() else {
                continue;
            };
            if !firm.closed && firm.course.is_none() {
                self.firms[at].course = self.best_course(matter, ship, here);
            }
        }
    }

    // The course that earns the most for the time it takes, if any earns at all.
    fn best_course(&self, matter: &Matter, ship: ShipId, here: PlaceId) -> Option<Course> {
        let firm = self
            .firms
            .iter()
            .find(|firm| firm.property == Property::Ship(ship))?;
        let capacity = matter.capacity(ship);
        let fuel_price = self.known(matter, here, here, matter.fuel(ship)).price;
        // What it earns, the time it takes, and the course.
        let mut best: Option<(u64, u64, Course)> = None;
        for &source in firm.stores.keys() {
            // A way it has no fuel to start is no course.
            let tank = matter.held(matter.hold(ship), matter.fuel(ship));
            if matter.burns(ship, here, source) > tank {
                continue;
            }
            for &destination in firm.stores.keys() {
                if source == destination {
                    continue;
                }
                let burns = matter
                    .burns(ship, here, source)
                    .saturating_add(matter.burns(ship, source, destination));
                let time = way(matter, here, source) + way(matter, source, destination);
                let time = time.max(1);
                for good in matter.goods() {
                    let buy = self.known(matter, here, source, good);
                    let sell = self.known(matter, here, destination, good).price;
                    // What others already go to fetch is not counted twice.
                    let claimed = self.claimed(source, good, matter);
                    let units = capacity.min(buy.stock.saturating_sub(claimed));
                    let earns = sell
                        .saturating_sub(buy.price)
                        .saturating_mul(units)
                        .saturating_sub(burns.saturating_mul(fuel_price));
                    let better = |(other, other_time, _)| {
                        // Cross products compare earnings per time without rounding to nothing.
                        u128::from(earns) * u128::from(other_time)
                            > u128::from(other) * u128::from(time)
                    };
                    if earns > 0 && best.is_none_or(better) {
                        let course = Course {
                            source,
                            destination,
                            good,
                            limit: sell.saturating_sub(1),
                        };
                        best = Some((earns, time, course));
                    }
                }
            }
        }
        best.map(|(_, _, course)| course)
    }

    // What ships with a course mean to buy of a good in a place.
    fn claimed(&self, source: PlaceId, good: GoodId, matter: &Matter) -> u64 {
        let ships = self.firms.iter().filter_map(|firm| {
            let course = firm.course.filter(|_| !firm.closed)?;
            let Property::Ship(ship) = firm.property else {
                return None;
            };
            // A load already aboard is no longer on the quay.
            let loaded = matter.ships()[ship.index()].state() == State::Docked(source)
                && self.cargo(matter, ship, course) > 0;
            let to_fetch = course.source == source && course.good == good && !loaded;
            to_fetch.then(|| matter.capacity(ship))
        });
        ships.sum()
    }

    // What a ship holds that it may sell at the end of its course: not the fuel of the way, nor
    // its spare parts.
    fn cargo(&self, matter: &Matter, ship: ShipId, course: Course) -> u64 {
        let held = matter.held(matter.hold(ship), course.good);
        let mut kept = 0;
        if course.good == matter.fuel(ship) {
            kept = matter.burns(ship, course.source, course.destination);
        }
        if matter
            .upkeep()
            .is_some_and(|upkeep| upkeep.part == course.good)
        {
            kept += SPARES;
        }
        held.saturating_sub(kept).min(matter.capacity(ship))
    }

    // After the market: ships leave, to fetch their cargo or to sell it.
    pub(crate) fn dispatch(&mut self, matter: &mut Matter, plan: &mut Plan) {
        for at in 0..self.firms.len() {
            let firm = &self.firms[at];
            let (Property::Ship(ship), Some(course), false) =
                (firm.property, firm.course, firm.closed)
            else {
                continue;
            };
            let State::Docked(here) = matter.ships()[ship.index()].state() else {
                continue;
            };
            if here != course.source {
                let empty = (course.good, Quantity::default());
                if !matter.sail(ship, course.source, empty, plan) {
                    self.firms[at].course = None;
                }
                continue;
            }
            let cargo = self.cargo(matter, ship, course);
            if cargo == 0 {
                // Nothing bought: think again.
                self.firms[at].course = None;
                continue;
            }
            // Short of fuel, it keeps its load and tries again tomorrow.
            let carrying = (course.good, Quantity::new(cargo));
            if matter.sail(ship, course.destination, carrying, plan) {
                let key = (course.destination, course.good);
                let paid = std::mem::take(&mut self.firms[at].spent);
                let cost = paid.div_ceil(cargo);
                let price = self
                    .known(matter, here, course.destination, course.good)
                    .price;
                let firm = &mut self.firms[at];
                firm.floors.insert(key, cost.max(1));
                firm.asks.insert(key, price.max(cost).max(1));
                firm.course = None;
            }
        }
    }
}

fn way(matter: &Matter, from: PlaceId, to: PlaceId) -> u64 {
    let distance = matter
        .place_position(from)
        .distance(matter.place_position(to));
    if distance == 0 {
        0
    } else {
        trip::duration(distance, PACE)
    }
}

// Keeps the reports of the day, and forgets the oldest.
pub(super) fn publish(news: &mut News, today: BTreeMap<(PlaceId, GoodId), Report>) {
    news.push_front(today);
    news.truncate(NEWS_KEPT);
}

#[cfg(test)]
mod tests;
