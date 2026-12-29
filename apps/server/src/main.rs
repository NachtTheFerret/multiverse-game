//! Runs the live world and serves the players. For now it imports content and shows the world.

mod game_day;
mod live;
mod socket;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use sim::id::RegionId;
use sim::world::World;

use thiserror::Error;

use crate::live::{Live, Saves};

const WORLD_SEED: u64 = 42;
const USAGE: &str = "usage: server import <folder> [--remove] | server serve";
// This machine only: there is no account or password yet.
const ADDRESS: &str = "127.0.0.1:4000";

/// Why the command failed.
#[derive(Debug, Error)]
enum ServerError {
    #[error("set DATABASE_URL to the address of the database, or run through `just`")]
    NoDatabase,
    #[error("set PHOTO_DIR to the folder of the world's photos, or run through `just`")]
    NoPhotoFolder,
    #[error(transparent)]
    GameDay(#[from] game_day::GameDayError),
    #[error(transparent)]
    Day(#[from] live::DayError),
    #[error("the world is empty: run `just import` first")]
    NoWorld,
    #[error("cannot listen on {ADDRESS}: {0}")]
    Listen(#[from] std::io::Error),
    #[error(transparent)]
    Content(#[from] content::ContentError),
    #[error(transparent)]
    Store(#[from] store::StoreError),
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["import", folder] => import(Path::new(folder), false).await,
        ["import", folder, "--remove"] => import(Path::new(folder), true).await,
        ["serve"] => serve().await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn database_url() -> Result<String, ServerError> {
    std::env::var("DATABASE_URL").map_err(|_| ServerError::NoDatabase)
}

fn photo_folder() -> Result<PathBuf, ServerError> {
    let folder = std::env::var_os("PHOTO_DIR").ok_or(ServerError::NoPhotoFolder)?;
    Ok(PathBuf::from(folder))
}

// The catalogue first, then the entities of the files that the world does not hold yet.
async fn import(folder: &Path, remove: bool) -> Result<String, ServerError> {
    let photos = photo_folder()?;
    let file = content::read_folder(folder)?;
    let pool = store::open(&database_url()?).await?;
    let saved = store::load(&pool, &photos).await?;
    let pending = store::prepare(&pool, &file, remove, saved.as_ref()).await?;
    let is_new = saved.is_none();
    let mut world = saved.unwrap_or_else(|| World::new(WORLD_SEED));
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    let entities = content::world::populate(&file, pending.catalog(), region, now)?;
    // Also when only the settings changed: a server still running on the old ones is then
    // refused at its next save. Settings and world are written together.
    let done = if is_new || entities > 0 || pending.report().is_new_version() {
        pending.commit_with(&photos, &mut world).await?
    } else {
        pending.commit().await?
    };
    let mut report = format!(
        "imported: {} new profiles, {} other new rows, {entities} new entities",
        done.profiles, done.others
    );
    for (what, rows) in [
        ("changed", &done.changed),
        ("removed", &done.removed),
        (
            "not in the files, kept (--remove takes them away)",
            &done.kept,
        ),
    ] {
        if !rows.is_empty() {
            report += &format!("\n{what}: {}", rows.join(", "));
        }
    }
    Ok(report)
}

// Refuses to start on a damaged save: showing a part of the world would mislead.
async fn serve() -> Result<String, ServerError> {
    let photos = photo_folder()?;
    let pool = store::open(&database_url()?).await?;
    let world = store::load(&pool, &photos)
        .await?
        .ok_or(ServerError::NoWorld)?;
    let catalog = store::load_catalog(&pool).await?;
    let listener = tokio::net::TcpListener::bind(ADDRESS).await?;
    let saves = Saves {
        pool,
        folder: photos,
    };
    let live = Arc::new(Live::new(
        world,
        catalog,
        Some(saves),
        game_day::read(std::env::var("GAME_DAY_SECONDS"))?,
    ));
    let clock = Arc::clone(&live);
    tokio::spawn(async move { clock.run().await });
    println!("server: listening on ws://{ADDRESS}/ws");
    let serving = axum::serve(listener, socket::router(Arc::clone(&live)));
    // Ctrl-C saves the days not saved yet, whatever is still connected.
    tokio::select! {
        served = serving => served?,
        stopped = tokio::signal::ctrl_c() => stopped?,
    }
    live.save().await?;
    Ok("server: stopped".to_owned())
}
