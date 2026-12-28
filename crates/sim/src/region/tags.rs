//! The tags an entity really has: birth profile, then added profiles, then its own.

use std::collections::BTreeMap;

use super::entity::{Entity, TagChange};
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::{Gesture, Profile, Tag, Visibility};
use crate::id::Id;

/// Where a tag comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSource {
    /// A profile of the entity.
    Profile(Id<Profile>),
    /// Written on the entity itself.
    Own,
}

/// A tag the entity has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveTag {
    /// The tag.
    pub tag: Id<Tag>,
    /// How easy it is to notice.
    pub visibility: Visibility,
    /// Where it comes from.
    pub source: TagSource,
}

impl Region {
    /// The real tags of an entity, by tag identifier. What it only seems to have or hide
    /// (`shows`, `masks`) matters once characters know things, and is left out.
    pub fn tags(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
    ) -> Result<Vec<EffectiveTag>, EntityError> {
        let entity = self.entity(id)?;
        let mut tags = BTreeMap::new();
        // Root first, so that a child profile can take away what its parent gives.
        let mut lineage: Vec<_> = catalog.lineage(entity.birth_profile_id).collect();
        lineage.reverse();
        // An added profile brings its parents too, but not the root of the type, which the
        // birth profile already applied. The latest gained has the last word.
        let mut gained: Vec<_> = self
            .added_profiles(id)
            .filter(|(_, added)| added.until.is_none())
            .collect();
        gained.sort_by_key(|&(profile, added)| (added.since, profile));
        let added = gained.into_iter().flat_map(|(profile, _)| {
            let mut own: Vec<_> = catalog
                .lineage(profile)
                .filter(|profile| profile.parent_id.is_some())
                .collect();
            own.reverse();
            own
        });
        for profile in lineage.into_iter().chain(added) {
            for tag in &profile.tags {
                match tag.gesture {
                    Gesture::Gives => {
                        let effective = EffectiveTag {
                            tag: tag.tag_id,
                            visibility: tag.visibility,
                            source: TagSource::Profile(profile.id),
                        };
                        tags.insert(tag.tag_id, effective);
                    }
                    Gesture::Removes => {
                        tags.remove(&tag.tag_id);
                    }
                    Gesture::Shows | Gesture::Masks => {}
                }
            }
        }
        let own = (id, Id::from_bits(0))..=(id, Id::from_bits(u64::MAX));
        for (&(_, tag), written) in self.tags.range(own) {
            match written.change {
                TagChange::Adds => {
                    let effective = EffectiveTag {
                        tag,
                        visibility: written.visibility,
                        source: TagSource::Own,
                    };
                    tags.insert(tag, effective);
                }
                TagChange::Removes => {
                    tags.remove(&tag);
                }
            }
        }
        Ok(tags.into_values().collect())
    }
}
