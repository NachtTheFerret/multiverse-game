//! What shocks do to a ship: its shield takes each one first and fills back with time, the hull
//! takes what is left and stays worn. A ship whose hull is gone breaks down where it is.

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::{Property, Protection};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{EntityError, Position, Region, Trip};
use crate::time::{GameTime, SECONDS_PER_DAY};

/// What shocks have left of a ship; only those struck have one. Points are in thousandths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    /// The hull lost.
    pub hull: u64,
    /// The shield spent, as of its last shock.
    pub shield: u64,
    /// When that was.
    pub at: GameTime,
    /// Whether the hull is gone: it sets out no more.
    pub broken: bool,
    /// Where it stopped, when it broke down under way.
    pub adrift: Option<Position>,
}

impl Damage {
    // What is still spent of the shield at a date, so many points a day having come back.
    fn spent(&self, recharge: u64, at: GameTime) -> u64 {
        let gone = at.seconds().saturating_sub(self.at.seconds());
        let back = u128::from(recharge) * u128::from(gone) / u128::from(SECONDS_PER_DAY);
        self.shield
            .saturating_sub(u64::try_from(back).unwrap_or(u64::MAX))
    }
}

impl Region {
    /// What shocks have left of a ship, if it was ever struck.
    pub fn damage(&self, id: Id<Entity>) -> Option<&Damage> {
        self.damaged.get(&id)
    }

    /// Refuses a ship broken down.
    pub(crate) fn check_sound(&self, id: Id<Entity>) -> Result<(), EntityError> {
        if self.damaged.get(&id).is_some_and(|damage| damage.broken) {
            return Err(EntityError::Broken(id));
        }
        Ok(())
    }

    // What the shield of a ship can still take at a date, in thousandths.
    pub(in crate::region) fn shield_left(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        at: GameTime,
    ) -> Result<u64, EntityError> {
        let protection = protection(catalog);
        let most = self.thousandths(catalog, id, protection.shield_property_id)?;
        let Some(damage) = self.damaged.get(&id).filter(|_| most > 0) else {
            return Ok(most);
        };
        let recharge = self.thousandths(catalog, id, protection.recharge_property_id)?;
        Ok(most.saturating_sub(damage.spent(recharge, at)))
    }

    // Whether it has a shield that the modes lowering shields do lower.
    pub(in crate::region) fn drops_shield(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
    ) -> Result<bool, EntityError> {
        let protection = protection(catalog);
        let most = self.thousandths(catalog, id, protection.shield_property_id)?;
        Ok(most > 0 && self.thousandths(catalog, id, protection.kept_property_id)? == 0)
    }

    // The seconds its shield takes to come up.
    pub(in crate::region) fn raise_seconds(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
    ) -> Result<u64, EntityError> {
        let raise = protection(catalog).raise_property_id;
        Ok(self.thousandths(catalog, id, raise)? / 1_000)
    }

    // A shock of so many thousandths, on a shield that is up or not. Says whether any of it got past the shield.
    pub(in crate::region) fn shock(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        amount: u64,
        up: bool,
        now: GameTime,
    ) -> Result<bool, EntityError> {
        let protection = protection(catalog);
        let shield = self.shield_left(catalog, id, now)?;
        let most = self.thousandths(catalog, id, protection.shield_property_id)?;
        let hull = self.thousandths(catalog, id, protection.hull_property_id)?;
        // Down, it takes nothing and keeps its charge.
        let taken = if up { shield.min(amount) } else { 0 };
        let past = amount - taken;
        // With no shield left to take it, even a shock of nothing gets through.
        let through = past > 0 || shield == 0 || !up;
        // A ship with neither keeps nothing.
        if most == 0 && hull == 0 {
            return Ok(through);
        }
        let damage = self.damaged.entry(id).or_default();
        damage.shield = most - (shield - taken);
        damage.at = now;
        // Never cut back to the most: a hull made smaller for a while loses nothing more by it.
        if hull > 0 {
            damage.hull = damage.hull.saturating_add(past);
        }
        let breaks = hull > 0 && damage.hull >= hull && !damage.broken;
        damage.broken |= breaks;
        self.saved = false;
        if breaks {
            self.departed.insert(id);
            self.break_down(id, now)?;
            // Its call for help; who hears it comes with what people know.
            let rules = catalog.rules();
            self.note(rules.and_then(|rules| rules.trip_acts.broken), id);
        }
        Ok(through)
    }

    // Under way through space, it stops where it is.
    fn break_down(&mut self, id: Id<Entity>, now: GameTime) -> Result<(), EntityError> {
        // One that is there already, not yet noted as arrived, is not in open space.
        let flying = |trip: &Trip| trip.space && now < trip.arrives;
        if !self.trips.get(&id).is_some_and(flying) {
            return Ok(());
        }
        let stopped = self.position(id, now)?;
        self.trips.remove(&id);
        if let Some(damage) = self.damaged.get_mut(&id) {
            damage.adrift = Some(stopped);
        }
        Ok(())
    }
}

fn protection(catalog: &Catalog) -> Protection {
    let rules = catalog.rules();
    rules.map(|rules| rules.protection).unwrap_or_default()
}

// The properties of a protection, for who has to check them.
pub(crate) fn properties(protection: Protection) -> [Option<Id<Property>>; 5] {
    [
        protection.hull_property_id,
        protection.shield_property_id,
        protection.recharge_property_id,
        protection.raise_property_id,
        protection.kept_property_id,
    ]
}
