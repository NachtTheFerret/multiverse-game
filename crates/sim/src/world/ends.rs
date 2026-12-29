//! What each end of a passage has of its own. Its access is that of the place it is.

use serde::{Deserialize, Serialize};

use super::{Gate, World};
use crate::catalog::Catalog;
use crate::catalog::records::Tag;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{EntityError, Region};

/// An end of passages, as its owner runs it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct End {
    /// Whose it is. Who may take control of it comes later.
    pub owner: Option<Id<Entity>>,
    /// Those with this tag are let in before the others.
    pub first: Option<Id<Tag>>,
}

impl World {
    /// Says whose a gate is and whom it lets go first, or takes it back.
    pub fn set_end(&mut self, gate: Gate, end: Option<End>) -> Result<(), EntityError> {
        if let Some(end) = end {
            self.check_gate(gate)?;
            self.ends.insert(gate, end);
        } else {
            self.ends.remove(&gate);
        }
        Ok(())
    }

    /// What a gate has of its own.
    pub fn end(&self, gate: Gate) -> Option<&End> {
        self.ends.get(&gate)
    }

    pub(super) fn goes_first(
        &self,
        catalog: &Catalog,
        here: &Region,
        traveller: Id<Entity>,
        gate: Gate,
    ) -> Result<bool, EntityError> {
        let Some(tag) = self.end(gate).and_then(|end| end.first) else {
            return Ok(false);
        };
        let tags = here.tags(catalog, traveller)?;
        Ok(tags.iter().any(|found| found.tag == tag))
    }
}
