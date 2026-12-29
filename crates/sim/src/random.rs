//! Every draw of chance in the world. The same seed always gives the same draws.

use std::collections::BTreeMap;

use rand_core::Rng;
use rand_pcg::Pcg32;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One series of draws per game rule, so that a new rule changes no other rule's draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stream {
    /// The placeholder event that moves the world until real rules exist.
    TestPulse,
}

impl Stream {
    // Written by hand so that reordering the variants changes no draw. Renaming or reordering
    // them still changes the photo: raise its version then. 1 and 2 belonged to the prototype:
    // never give them to another rule.
    const fn number(self) -> u64 {
        match self {
            Self::TestPulse => 0,
        }
    }
}

/// The state of chance: saved with the world, so that a reload draws what comes next.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Randomness {
    seed: u64,
    streams: BTreeMap<Stream, Pcg32>,
}

impl Randomness {
    /// Chance as it is at the birth of a world.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            streams: BTreeMap::new(),
        }
    }

    /// The seed of the world, for draws that depend on nothing that happened before.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// A number from 0 to `bound - 1`, each as likely as the others.
    pub fn below(&mut self, stream: Stream, bound: u32) -> u32 {
        assert!(bound > 0, "a draw needs at least one possible result");
        let seed = self.seed;
        let generator = self
            .streams
            .entry(stream)
            .or_insert_with(|| generator(seed, stream.number()));
        // The lowest values would make some results likelier than others: draw again.
        let rejected = bound.wrapping_neg() % bound;
        loop {
            let value = generator.next_u32();
            if value >= rejected {
                return value % bound;
            }
        }
    }
}

// Hashing keeps the streams of neighbouring seeds unrelated.
fn generator(seed: u64, stream: u64) -> Pcg32 {
    let hash: [u8; 32] = Sha256::new()
        .chain_update(seed.to_le_bytes())
        .chain_update(stream.to_le_bytes())
        .finalize()
        .into();
    let word = |start: usize| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&hash[start..start + 8]);
        u64::from_le_bytes(bytes)
    };
    Pcg32::new(word(0), word(8))
}

#[cfg(test)]
mod tests;
