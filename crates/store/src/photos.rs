//! Saves the world as photo files, listed in the database. A save is a pass: the files are
//! written first, then the pass is recorded in one transaction. A crash in between leaves
//! the previous pass whole. A region that did not change keeps the file it had.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use sim::id::RegionId;
use sim::photo::{self, Photos};
use sim::world::World;
use sqlx::{PgConnection, PgPool, Row};

use crate::StoreError;

// Any number: it only has to be the same for every save.
const SAVE_LOCK: i64 = 0x5341_5645;

/// What a save did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    /// The number of the pass, counted from 1.
    pub pass: i64,
    /// Regions written; the others had not changed.
    pub regions_written: usize,
}

// A photo file and the digest of its content.
#[derive(Debug, Clone)]
struct Part {
    file: String,
    digest: String,
}

// The parts of a pass: the whole world under `None`, then each region.
type Parts = BTreeMap<Option<i32>, Part>;

/// Saves the world in `folder`. Nothing counts as saved if it fails.
pub async fn save(pool: &PgPool, folder: &Path, world: &mut World) -> Result<Saved, StoreError> {
    let mut transaction = pool.begin().await?;
    let saved = save_in(&mut transaction, folder, world).await?;
    transaction.commit().await?;
    world.mark_saved(saved.pass.cast_unsigned());
    Ok(saved)
}

// Saves within a transaction of the caller, who commits it and then marks the world saved.
pub(crate) async fn save_in(
    transaction: &mut PgConnection,
    folder: &Path,
    world: &World,
) -> Result<Saved, StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SAVE_LOCK)
        .execute(&mut *transaction)
        .await?;
    let (previous_pass, previous) = latest(&mut *transaction).await?;
    // A region that did not change keeps its file: that of the pass this world comes from, so
    // another program having saved in between would mix two worlds.
    if previous_pass.cast_unsigned() != world.saved_pass() {
        return Err(StoreError::Overtaken);
    }
    let pass = previous_pass + 1;
    fs::create_dir_all(folder).map_err(|source| file_error(folder, source))?;

    let mut parts = Parts::new();
    parts.insert(None, write(folder, "core", &photo::take_core(world))?);
    let mut regions_written = 0;
    for region in world.regions() {
        let number = column(region.id());
        let kept = previous
            .get(&Some(number))
            .filter(|part| region.is_saved() && folder.join(&part.file).is_file());
        let part = match kept {
            Some(part) => part.clone(),
            None => {
                regions_written += 1;
                let name = format!("region-{number}");
                write(folder, &name, &photo::take_region(region))?
            }
        };
        parts.insert(Some(number), part);
    }
    // The new names must be on disk before the database says they exist.
    sync_folder(folder)?;

    let at = world.now().seconds().cast_signed();
    for (region, part) in &parts {
        sqlx::query(
            "INSERT INTO backup (pass, at, region_id, file, digest, catalog_version) \
             VALUES ($1, $2, $3, $4, $5, (SELECT max(version) FROM catalog_version))",
        )
        .bind(pass)
        .bind(at)
        .bind(region)
        .bind(&part.file)
        .bind(&part.digest)
        .execute(&mut *transaction)
        .await?;
    }
    Ok(Saved {
        pass,
        regions_written,
    })
}

/// The world of the last pass, or `None` if it was never saved. A missing or damaged file
/// refuses the whole load.
pub async fn load(pool: &PgPool, folder: &Path) -> Result<Option<World>, StoreError> {
    let mut connection = pool.acquire().await?;
    let (pass, parts) = latest(&mut connection).await?;
    let mut core = None;
    let mut regions = BTreeMap::new();
    for (region, part) in parts {
        let path = folder.join(&part.file);
        let bytes = fs::read(&path).map_err(|source| file_error(&path, source))?;
        if digest(&bytes) != part.digest {
            return Err(StoreError::Damaged(path));
        }
        match region {
            None => core = Some(bytes),
            Some(number) => {
                let id = u32::try_from(number)
                    .ok()
                    .and_then(|number| RegionId::new(number).ok())
                    .ok_or_else(|| StoreError::Unreadable(format!("region {number}")))?;
                regions.insert(id, bytes);
            }
        }
    }
    match core {
        Some(core) => {
            let mut world = photo::load(&Photos { core, regions })?;
            world.mark_saved(pass.cast_unsigned());
            Ok(Some(world))
        }
        None => Ok(None),
    }
}

async fn latest(connection: &mut PgConnection) -> Result<(i64, Parts), StoreError> {
    let rows = sqlx::query(
        "SELECT pass, region_id, file, digest FROM backup \
         WHERE pass = (SELECT max(pass) FROM backup)",
    )
    .fetch_all(connection)
    .await?;
    let mut pass = 0;
    let mut parts = Parts::new();
    for row in rows {
        pass = row.try_get("pass")?;
        let part = Part {
            file: row.try_get("file")?,
            digest: row.try_get("digest")?,
        };
        parts.insert(row.try_get("region_id")?, part);
    }
    Ok((pass, parts))
}

fn column(region: RegionId) -> i32 {
    // A region holds in 24 bits.
    i32::try_from(region.number()).expect("24 bits fit in an i32")
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn file_error(path: &Path, source: io::Error) -> StoreError {
    StoreError::File {
        path: path.to_owned(),
        source,
    }
}

// The file is named after its content, so an older pass is never written over. It is written
// aside and renamed, so a crash leaves no half file under that name.
fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<Part, StoreError> {
    let digest = digest(bytes);
    let file = format!("{name}-{digest}.photo");
    let path = folder.join(&file);
    let whole = fs::read(&path).is_ok_and(|found| found == bytes);
    if !whole {
        let aside: PathBuf = folder.join(format!("{file}.{}.tmp", std::process::id()));
        let written = File::create(&aside).and_then(|mut handle| {
            handle.write_all(bytes)?;
            handle.sync_all()
        });
        written
            .and_then(|()| fs::rename(&aside, &path))
            .map_err(|source| file_error(&path, source))?;
    }
    Ok(Part { file, digest })
}

// Windows cannot open a folder to flush it, and does not need it for a rename.
fn sync_folder(folder: &Path) -> Result<(), StoreError> {
    if cfg!(unix) {
        File::open(folder)
            .and_then(|handle| handle.sync_all())
            .map_err(|source| file_error(folder, source))?;
    }
    Ok(())
}
