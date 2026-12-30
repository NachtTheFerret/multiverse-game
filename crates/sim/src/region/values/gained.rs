//! What the profiles gained after birth bring: they are of any type, and the last one gained
//! has the last word.

use crate::catalog::Catalog;
use crate::catalog::records::{Profile, Property};
use crate::id::Id;
use crate::region::Region;
use crate::region::entity::{AddedProfile, Entity};

/// An added profile then its parents, as they apply to an entity born from `birth`. The root of
/// the type of the birth profile is left out: the birth already applied it.
pub(in crate::region) fn brought(
    catalog: &Catalog,
    birth: Id<Profile>,
    added: Id<Profile>,
) -> impl Iterator<Item = &Profile> {
    let born_as = catalog.profile(birth).map(|profile| profile.type_id);
    catalog
        .lineage(added)
        .filter(move |p| p.parent_id.is_some() || Some(p.type_id) != born_as)
}

impl Region {
    /// The added profiles that still apply, in the order they were gained.
    pub(in crate::region) fn gained(&self, id: Id<Entity>) -> Vec<(Id<Profile>, AddedProfile)> {
        let mut gained: Vec<_> = self
            .added_profiles(id)
            .filter(|(_, added)| added.until.is_none())
            .collect();
        gained.sort_by_key(|&(_, added)| (added.since, added.rank));
        gained
    }

    /// The profile that rules a property of an entity: its birth profile, or the added one that
    /// brought a property its birth does not give. Nothing if the entity does not have it.
    pub(in crate::region) fn model(
        &self,
        catalog: &Catalog,
        entity: &Entity,
        property: Id<Property>,
    ) -> Option<Id<Profile>> {
        let birth = entity.birth_profile_id;
        let mut model = catalog.concerns(birth, property).then_some(birth);
        for (added, _) in self.gained(entity.id) {
            let mut profiles = brought(catalog, birth, added);
            match profiles.find_map(|profile| profile.values.get(&property)?.has) {
                Some(true) if model != Some(birth) => model = Some(added),
                Some(true) => {}
                Some(false) => model = None,
                None => {}
            }
        }
        model
    }
}
