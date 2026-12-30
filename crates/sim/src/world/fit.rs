//! What a living world uses of its catalogue, so that a new one takes nothing from under it.

use std::collections::BTreeSet;

use super::{Accepted, World};
use crate::catalog::Catalog;
use crate::catalog::records::{Property, Tag};
use crate::id::Id;
use crate::region::{Access, Region};

impl World {
    /// The names every entity goes by, wherever it is: in a system or between two.
    pub fn names(&self) -> BTreeSet<&str> {
        let carried = self.voyages.values().map(|voyage| &voyage.load);
        let regions = self.regions().chain(carried);
        let entities = regions.flat_map(Region::all_entities);
        entities.filter_map(|e| e.name.as_deref()).collect()
    }

    /// What the world uses and `after` no longer allows, one sentence each, named as `before`
    /// names it. Nothing is changed.
    pub fn unfit(&self, before: &Catalog, after: &Catalog) -> Vec<String> {
        let carried = self.voyages.values().map(|voyage| &voyage.load);
        let regions = self.regions().chain(carried);
        let mut problems: BTreeSet<_> = regions
            .flat_map(|region| region.unfit(before, after))
            .collect();
        let mut property = |id: Option<Id<Property>>, by: &str| {
            if let Some(id) = id.filter(|&id| after.property(id).is_none()) {
                let name = before.property(id).map_or("?", |row| row.name.as_str());
                problems.insert(format!("property {name} is still read by {by}"));
            }
        };
        for (name, means) in &self.means {
            property(means.range, name);
            property(means.load, name);
        }
        property(self.transit.size, "crossings");
        property(self.transit.patience, "crossings");
        for accepted in self.passages.values().flat_map(|passage| &passage.accepts) {
            if let Accepted::Number {
                property: asked, ..
            } = *accepted
            {
                property(Some(asked), "a passage");
            }
        }
        let mut tag = |id: Option<Id<Tag>>, by: &str| {
            if let Some(id) = id.filter(|&id| after.tag(id).is_none()) {
                let name = before.tag(id).map_or("?", |row| row.name.as_str());
                problems.insert(format!("tag {name} is still asked by {by}"));
            }
        };
        for (name, means) in &self.means {
            tag(means.through, name);
        }
        for end in self.ends.values() {
            tag(end.first, "a gate");
        }
        for passage in self.passages.values() {
            if let Some(Access::Reserved(reserved)) = passage.access {
                tag(Some(reserved), "a passage");
            }
        }
        for accepted in self.passages.values().flat_map(|passage| &passage.accepts) {
            if let Accepted::Tag(asked) = *accepted {
                tag(Some(asked), "a passage");
            }
        }
        for hazard in self.passages.values().filter_map(|passage| passage.hazard) {
            if after.effect(hazard.effect_id).is_none() {
                let effect = before.effect(hazard.effect_id);
                let name = effect.map_or("?", |row| row.name.as_str());
                problems.insert(format!("effect {name} is still risked in a passage"));
            }
        }
        problems.into_iter().collect()
    }
}
