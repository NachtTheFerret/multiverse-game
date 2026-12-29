//! What is kept: the catalogue in PostgreSQL, and the photos of the living world, which stays
//! in memory.

use std::time::Duration;

use sim::catalog::CatalogError;
pub use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::PgPoolOptions;
use thiserror::Error;

mod catalog;
mod import;
mod photos;
mod text;

pub use catalog::load_catalog;
pub use import::{Imported, Pending, import, prepare};
pub use photos::{Saved, load, save};

static MIGRATIONS: Migrator = sqlx::migrate!();

/// Why the database refused or could not be used.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The database cannot be reached, or refused a request.
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    /// The tables could not be created or brought up to date.
    #[error("database migration: {0}")]
    Migration(#[from] MigrateError),
    /// A stored row that this program does not understand.
    #[error("the database holds `{0}`, which this program does not know")]
    Unreadable(String),
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] content::ContentError),
    /// The catalogue of the files and the one stored do not hold together.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// A photo file or its folder could not be read or written.
    #[error("{path}: {source}")]
    File {
        /// The file or folder.
        path: std::path::PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A photo file that is not the one that was saved.
    #[error("{0}: this photo is damaged")]
    Damaged(std::path::PathBuf),
    /// The database holds a save this world does not come from.
    #[error("the world was saved by another program meanwhile: nothing written, run again")]
    Overtaken,
    /// A photo that cannot be loaded.
    #[error(transparent)]
    Photo(#[from] sim::photo::PhotoError),
    /// The new settings would take away what the living world uses.
    #[error("nothing was written, the world still uses what would go: {}", .0.join("; "))]
    InUse(Vec<String>),
}

/// Connects and brings the tables up to date.
pub async fn open(url: &str) -> Result<PgPool, StoreError> {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(5))
        .connect(url)
        .await?;
    migrate(&pool).await?;
    Ok(pool)
}

/// Brings the tables up to date.
pub async fn migrate(pool: &PgPool) -> Result<(), StoreError> {
    MIGRATIONS.run(pool).await?;
    Ok(())
}
