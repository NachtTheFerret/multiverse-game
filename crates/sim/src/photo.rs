//! The photos of a world, as bytes that can be kept and loaded again: one for what belongs to
//! the whole world (clock, events to come, chance, last order) and one for each region.
//!
//! Layout of each: the mark, the format version, the digest of the body, then the body (MessagePack
//! with field names).

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::id::RegionId;
use crate::region::Region;
use crate::world::World;

const CORE_MARK: &[u8; 4] = b"MVWC";
const REGION_MARK: &[u8; 4] = b"MVWR";
// Raise it whenever the content of the world changes shape.
const VERSION: u16 = 34;
const DIGEST_LENGTH: usize = 32;

/// Why a photo was refused. Nothing is loaded from a refused photo.
#[derive(Debug, Error)]
pub enum PhotoError {
    /// The bytes are not a photo of a world.
    #[error("this is not a photo of a world")]
    NotAPhoto,
    /// The photo was taken by a program with another format.
    #[error("photo of version {found}, this program reads version {VERSION}")]
    OtherVersion {
        /// Version written in the photo.
        found: u16,
    },
    /// The content does not match its digest.
    #[error("the photo is damaged")]
    Damaged,
    /// The content is intact but does not describe a world.
    #[error("the photo cannot be read: {0}")]
    Unreadable(#[from] rmp_serde::decode::Error),
}

/// All the photos of a world at one date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photos {
    /// What belongs to the whole world.
    pub core: Vec<u8>,
    /// Each region, by number.
    pub regions: BTreeMap<RegionId, Vec<u8>>,
}

/// Takes every photo of a world. Equal worlds give equal bytes.
pub fn take(world: &World) -> Photos {
    Photos {
        core: take_core(world),
        regions: world
            .regions()
            .map(|region| (region.id(), take_region(region)))
            .collect(),
    }
}

/// Takes the photo of what belongs to the whole world.
pub fn take_core(world: &World) -> Vec<u8> {
    seal(CORE_MARK, &body(world))
}

/// Takes the photo of one region.
pub fn take_region(region: &Region) -> Vec<u8> {
    seal(REGION_MARK, &body(region))
}

/// Loads a world from its photos. Its regions count as saved.
pub fn load(photos: &Photos) -> Result<World, PhotoError> {
    let mut world: World = open(CORE_MARK, &photos.core)?;
    for (&id, photo) in &photos.regions {
        let region: Region = open(REGION_MARK, photo)?;
        if region.id() != id {
            return Err(PhotoError::Damaged);
        }
        world.restore_region(region);
    }
    Ok(world)
}

/// A short text that is the same for equal worlds and differs otherwise.
pub fn fingerprint(world: &World) -> String {
    let photos = take(world);
    let mut all = Sha256::new_with_prefix(&photos.core);
    for region in photos.regions.values() {
        all.update(region);
    }
    all.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn seal(mark: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut photo = Vec::with_capacity(mark.len() + 2 + DIGEST_LENGTH + body.len());
    photo.extend_from_slice(mark);
    photo.extend_from_slice(&VERSION.to_le_bytes());
    photo.extend_from_slice(&Sha256::digest(body));
    photo.extend_from_slice(body);
    photo
}

fn open<T: DeserializeOwned>(mark: &[u8; 4], photo: &[u8]) -> Result<T, PhotoError> {
    let rest = photo.strip_prefix(mark).ok_or(PhotoError::NotAPhoto)?;
    let (version, rest) = rest.split_first_chunk().ok_or(PhotoError::Damaged)?;
    let found = u16::from_le_bytes(*version);
    if found != VERSION {
        return Err(PhotoError::OtherVersion { found });
    }
    let (digest, body) = rest
        .split_first_chunk::<DIGEST_LENGTH>()
        .ok_or(PhotoError::Damaged)?;
    if digest[..] != Sha256::digest(body)[..] {
        return Err(PhotoError::Damaged);
    }
    Ok(rmp_serde::from_slice(body)?)
}

fn body<T: Serialize>(part: &T) -> Vec<u8> {
    // Writing to memory cannot fail, and the world holds nothing MessagePack cannot write.
    rmp_serde::to_vec_named(part).expect("a world can always be written")
}

#[cfg(test)]
mod tests;
