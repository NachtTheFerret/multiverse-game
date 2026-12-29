//! How long a day of the game lasts at the pace of the game.

use std::env::VarError;
use std::time::Duration;

use thiserror::Error;

// A year of the game in a week: a day of the game lasts 7/365 of a day.
const DEFAULT_SECONDS: u64 = 1_657;

/// The length asked for is not one.
#[derive(Debug, Error)]
#[error("GAME_DAY_SECONDS must be a whole number of seconds above zero")]
pub struct GameDayError;

/// The length of a day, from what `GAME_DAY_SECONDS` holds.
pub fn read(variable: Result<String, VarError>) -> Result<Duration, GameDayError> {
    let seconds = match variable {
        Ok(text) => text.parse().map_err(|_| GameDayError)?,
        Err(VarError::NotPresent) => DEFAULT_SECONDS,
        Err(VarError::NotUnicode(_)) => return Err(GameDayError),
    };
    if seconds == 0 {
        return Err(GameDayError);
    }
    Ok(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests;
