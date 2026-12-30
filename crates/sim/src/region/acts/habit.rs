//! Getting used to an act: each time it is done to someone, they feel less of what it changes,
//! and they forget it when it stops.

use serde::{Deserialize, Serialize};

use crate::catalog::records::{ActionWear, Profile, Property};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::reading::Reading;
use crate::region::wear::days_for;
use crate::region::{EntityError, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

// Times are counted in thousandths, so that what is half forgotten counts for half.
const ONCE: u64 = 1_000;

/// What a count is kept for: an entity, an act and a property it changes.
pub(in crate::region) type Kept = (Id<Entity>, Id<Profile>, Id<Property>);

/// How many times an act was done to someone, as far as they remember, and when last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActHabit {
    /// The times remembered at `last`, in thousandths.
    pub times: u64,
    /// The day it was last done.
    pub last: GameTime,
}

impl Region {
    // What an entity feels today of an act that changes a property, and remembers it once more.
    pub(in crate::region) fn get_used(
        &mut self,
        reading_of: &crate::catalog::Catalog,
        entity: Id<Entity>,
        (act, property): (Id<Profile>, Id<Property>),
        wear: ActionWear,
        amount: Value,
        now: GameTime,
    ) -> Result<Value, EntityError> {
        let recover = match (wear.days_property_id, reading_of.rules()) {
            (Some((of, stretch)), Some(rules)) => {
                let mut reading = Reading::new(self, reading_of);
                let row = self.entity(entity)?;
                match self.share(&mut reading, rules, row, of)? {
                    Some(percent) => days_for(rules, wear.recover_days, percent, stretch),
                    None => wear.recover_days,
                }
            }
            _ => wear.recover_days,
        };
        let key = (entity, act, property);
        let held = self.act_habits.get(&key);
        let held = held.map_or(0, |habit| remembered(*habit, recover, now));
        let most = u64::from(wear.times) * ONCE;
        let felt = felt(held, most, wear.lasting);
        let times = (held + ONCE).min(most);
        self.act_habits.insert(key, ActHabit { times, last: now });
        self.saved = false;
        let part = i128::from(amount.thousandths()) * i128::from(felt) / 1_000;
        let part = i64::try_from(part).expect("no more than the amount");
        Ok(Value::from_thousandths(part))
    }
}

// What is left of the times remembered: half of them after `recover` days without, a third after
// twice that.
fn remembered(habit: ActHabit, recover: u32, now: GameTime) -> u64 {
    let days = now.seconds().saturating_sub(habit.last.seconds()) / SECONDS_PER_DAY;
    let recover = u64::from(recover.max(1));
    let left = u128::from(habit.times) * u128::from(recover) / u128::from(recover + days);
    u64::try_from(left).expect("no more than before")
}

// The share of an act felt, in thousandths: all of it the first time, `lasting` percent of it
// once done `most` times.
fn felt(times: u64, most: u64, lasting: u8) -> u64 {
    let lost = 1_000 - u64::from(lasting.min(100)) * 10;
    1_000 - lost * times.min(most) / most.max(1)
}

#[cfg(test)]
mod tests;
