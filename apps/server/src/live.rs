//! The world as it runs: its pace, the days that go by and their saves.

use std::path::PathBuf;
use std::time::Duration;

use protocol::Pace;
use protocol::view::History;
use sim::catalog::Catalog;
use sim::world::World;
use store::{PgPool, StoreError};
use thiserror::Error;
use tokio::sync::{RwLock, watch};
use tokio::time::Instant;

// A fast world is saved this often, not at each day.
const SAVE_EVERY: Duration = Duration::from_secs(5);

/// Why a day did not go by as it should.
#[derive(Debug, Error)]
pub enum DayError {
    /// The world could not be computed.
    #[error("the day could not be computed: {0}")]
    Beat(#[from] sim::region::EntityError),
    /// An earlier day stopped halfway.
    #[error("an earlier day stopped halfway: restart to go back to the last save")]
    Broken,
    /// It could not be saved.
    #[error("the world could not be saved: {0}")]
    Save(#[from] StoreError),
}

/// Where the world is saved.
pub struct Saves {
    /// The database.
    pub pool: PgPool,
    /// The folder of the photos.
    pub folder: PathBuf,
}

/// The world and what was done to it.
pub struct State {
    /// The world.
    pub world: World,
    /// What the values were, since the server started.
    pub history: History,
    // Days went by since the last save.
    unsaved: bool,
    // A day stopped halfway: the world in memory is no longer one to go on with or to save.
    broken: bool,
    saved_at: Instant,
}

/// A running world, shared by the connections and the clock.
pub struct Live {
    /// The catalogue, which nothing changes while the server runs.
    pub catalog: Catalog,
    state: RwLock<State>,
    saves: Option<Saves>,
    // How long a day of the game lasts.
    game_day: Duration,
    pace: watch::Sender<Pace>,
    // Counts what happened, so that connections show it.
    changes: watch::Sender<u64>,
    failed: watch::Sender<u64>,
}

impl Live {
    /// A world at rest. Without saves, nothing is written.
    pub fn new(world: World, catalog: Catalog, saves: Option<Saves>, game_day: Duration) -> Self {
        let mut history = History::default();
        // A world that cannot be read says so on its first day.
        let _ = history.record(&world, &catalog);
        Self {
            catalog,
            state: RwLock::new(State {
                world,
                history,
                unsaved: false,
                broken: false,
                saved_at: Instant::now(),
            }),
            saves,
            game_day,
            pace: watch::Sender::new(Pace::Paused),
            changes: watch::Sender::new(0),
            failed: watch::Sender::new(0),
        }
    }

    /// The world, to be read.
    pub async fn read(&self) -> tokio::sync::RwLockReadGuard<'_, State> {
        self.state.read().await
    }

    /// How fast time goes.
    pub fn pace(&self) -> Pace {
        *self.pace.borrow()
    }

    /// Told each time the world or its pace changes.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// Told each time a day fails.
    pub fn failures(&self) -> watch::Receiver<u64> {
        self.failed.subscribe()
    }

    /// Changes the pace. A pause saves what is not saved yet.
    pub async fn set_pace(&self, pace: Pace) {
        // The same pace again must not start the day over.
        self.pace
            .send_if_modified(|had| std::mem::replace(had, pace) != pace);
        if pace == Pace::Paused
            && let Err(error) = self.save().await
        {
            self.stop(&error);
        }
        self.tell();
    }

    /// Lets one day go by and saves it, at once when time stands still. Asked while time runs,
    /// it adds a day, saved with the running ones.
    pub async fn step(&self) {
        let done = self.pass_day().await;
        if let Err(error) = done {
            self.stop(&error);
        }
        self.tell();
    }

    async fn pass_day(&self) -> Result<(), DayError> {
        let mut state = self.state.write().await;
        if state.broken {
            return Err(DayError::Broken);
        }
        if let Err(error) = state.world.pass_day(&self.catalog) {
            state.broken = true;
            return Err(error.into());
        }
        state.unsaved = true;
        let State { world, history, .. } = &mut *state;
        history.record(world, &self.catalog)?;
        if self.pace() == Pace::Paused || state.saved_at.elapsed() >= SAVE_EVERY {
            self.write(&mut state).await?;
        }
        Ok(())
    }

    /// Saves the days not saved yet.
    pub async fn save(&self) -> Result<(), DayError> {
        let mut state = self.state.write().await;
        self.write(&mut state).await
    }

    async fn write(&self, state: &mut State) -> Result<(), DayError> {
        if state.broken {
            return Err(DayError::Broken);
        }
        if let Some(saves) = self.saves.as_ref().filter(|_| state.unsaved) {
            store::save(&saves.pool, &saves.folder, &mut state.world).await?;
        }
        state.unsaved = false;
        state.saved_at = Instant::now();
        Ok(())
    }

    // A day that fails stops time: going on would build on a world that is not the saved one.
    fn stop(&self, error: &DayError) {
        eprintln!("server: {error}");
        self.pace.send_replace(Pace::Paused);
        self.failed.send_modify(|count| *count += 1);
    }

    fn tell(&self) {
        self.changes.send_modify(|count| *count += 1);
    }

    fn period(&self, pace: Pace) -> Option<Duration> {
        match pace {
            Pace::Paused => None,
            Pace::Fast => Some(Duration::from_secs(1)),
            Pace::Faster => Some(Duration::from_millis(100)),
            Pace::Game => Some(self.game_day),
        }
    }

    /// Makes the days go by at the pace asked, for as long as the server runs.
    pub async fn run(&self) {
        let mut asked = self.pace.subscribe();
        loop {
            let pace = *asked.borrow_and_update();
            let changed = match self.period(pace) {
                None => asked.changed().await,
                Some(period) => tokio::select! {
                    changed = asked.changed() => changed,
                    () = tokio::time::sleep(period) => {
                        self.step().await;
                        Ok(())
                    }
                },
            };
            // The sender lives in `self`: it cannot be gone.
            if changed.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
impl Live {
    // No sound content makes a day fail: the mark it leaves is put by hand.
    pub(crate) async fn break_for_test(&self) {
        self.state.write().await.broken = true;
    }
}

#[cfg(test)]
mod tests;
