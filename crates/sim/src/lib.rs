//! Every rule of the world.
//!
//! This crate must stay deterministic: the same start and the same orders always give
//! the same world. It has no network, file, database or real-clock access, and it
//! depends on no other crate of this repository.

// A number conversion that silently loses value would break replays or account totals.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
// Floats are reserved for positions in scenes. A scene module allows them locally.
#![deny(clippy::float_arithmetic)]

pub mod economy;
pub mod ledger;
pub mod matter;
pub mod people;
pub mod photo;
pub mod queue;
pub mod random;
pub mod time;
pub mod world;
