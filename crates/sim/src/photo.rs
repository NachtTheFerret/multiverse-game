//! The photo of a world: all of it, as bytes that can be kept and loaded again.
//!
//! Layout: the mark, the format version, the digest of the body, then the body (MessagePack
//! with field names).

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::world::World;

const MARK: &[u8; 4] = b"MVWP";
// Raise it whenever the content of the world changes shape.
const VERSION: u16 = 13;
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

/// Takes the photo of a world. Equal worlds give equal bytes.
pub fn take(world: &World) -> Vec<u8> {
    let body = body(world);
    let mut photo = Vec::with_capacity(MARK.len() + 2 + DIGEST_LENGTH + body.len());
    photo.extend_from_slice(MARK);
    photo.extend_from_slice(&VERSION.to_le_bytes());
    photo.extend_from_slice(&Sha256::digest(&body));
    photo.extend_from_slice(&body);
    photo
}

/// Loads the world of a photo.
pub fn load(photo: &[u8]) -> Result<World, PhotoError> {
    let rest = photo.strip_prefix(MARK).ok_or(PhotoError::NotAPhoto)?;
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

/// A short text that is the same for equal worlds and differs otherwise.
pub fn fingerprint(world: &World) -> String {
    Sha256::digest(body(world))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn body(world: &World) -> Vec<u8> {
    // Writing to memory cannot fail, and the world holds nothing MessagePack cannot write.
    rmp_serde::to_vec_named(world).expect("a world can always be written")
}

#[cfg(test)]
mod tests;
