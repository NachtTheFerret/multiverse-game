//! The events still to happen, earliest first.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::time::GameTime;

/// Events waiting for their date. At the same date, the first scheduled comes out first.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventQueue<E> {
    // The number breaks ties, so the order never depends on anything but the history.
    events: BTreeMap<(GameTime, u64), E>,
    scheduled: u64,
}

impl<E> Default for EventQueue<E> {
    fn default() -> Self {
        Self {
            events: BTreeMap::new(),
            scheduled: 0,
        }
    }
}

impl<E> EventQueue<E> {
    /// Adds an event that happens at `date`.
    pub fn schedule(&mut self, date: GameTime, event: E) {
        self.events.insert((date, self.scheduled), event);
        self.scheduled += 1;
    }

    /// Removes and returns the next event, if it happens at `until` or before.
    pub fn pop_due(&mut self, until: GameTime) -> Option<(GameTime, E)> {
        let entry = self.events.first_entry()?;
        let date = entry.key().0;
        (date <= until).then(|| (date, entry.remove()))
    }

    /// Number of events waiting.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether no event is waiting.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

#[cfg(test)]
mod tests;
