//! Saves against a real PostgreSQL and real files.

use std::fs;
use std::path::{Path, PathBuf};

use content::files::File;
use content::{read_folder, world};
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::photo;
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use sqlx::PgPool;
use store::{Saved, StoreError, load, migrate, save};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("photos-{name}-{}", std::process::id()));
        // Left by an earlier run that had the same process number.
        let _ = fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn files_of(&self, part: &str) -> Vec<PathBuf> {
        let entries = fs::read_dir(&self.0).expect("the folder");
        let paths = entries.map(|entry| entry.expect("an entry").path());
        let named = |path: &PathBuf| {
            path.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(part))
        };
        paths.filter(named).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn region(number: u32) -> RegionId {
    RegionId::new(number).expect("a small region")
}

fn trial() -> (File, Catalog) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let file = read_folder(&folder).expect("readable files");
    let catalog = content::compile::compile(&file, &mut Default::default());
    (file, catalog.expect("a sound catalogue"))
}

// The trial entities in two regions.
fn two_regions() -> World {
    let (file, catalog) = trial();
    let mut world = World::new(7);
    for number in [1, 2] {
        let region = world.region_mut(region(number));
        world::populate(&file, &catalog, region, GameTime::START).expect("trial entities");
    }
    world
}

// A change in region 2 only, and a day that passes.
fn change(world: &mut World) {
    let (_, catalog) = trial();
    let part = world.region_mut(region(2));
    let entity = part.entities().next().expect("an entity").id;
    let profile = catalog
        .profiles()
        .find(|p| p.name == "Lieu")
        .expect("a place");
    part.create(&catalog, None, profile.id, GameTime::START)
        .expect("created");
    part.set_location(entity, None).expect("no loop");
    world.run_until(GameTime::from_seconds(
        world.now().seconds() + SECONDS_PER_DAY,
    ));
}

async fn loaded(pool: &PgPool, folder: &Folder) -> String {
    let world = load(pool, &folder.0)
        .await
        .expect("readable")
        .expect("saved");
    photo::fingerprint(&world)
}

#[sqlx::test(migrations = false)]
async fn gives_back_the_world_it_saved(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("back");
    assert!(load(&pool, &folder.0).await.expect("readable").is_none());
    let mut world = two_regions();

    let saved = save(&pool, &folder.0, &mut world).await.expect("saved");

    assert_eq!(
        saved,
        Saved {
            pass: 1,
            regions_written: 2
        }
    );
    assert_eq!(loaded(&pool, &folder).await, photo::fingerprint(&world));
}

#[sqlx::test(migrations = false)]
async fn rewrites_only_the_region_that_changed(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("changed");
    let mut world = two_regions();
    save(&pool, &folder.0, &mut world).await.expect("saved");
    change(&mut world);

    let saved = save(&pool, &folder.0, &mut world).await.expect("saved");

    assert_eq!(
        saved,
        Saved {
            pass: 2,
            regions_written: 1
        }
    );
    assert_eq!(folder.files_of("region-1-").len(), 1);
    assert_eq!(folder.files_of("region-2-").len(), 2);
    assert_eq!(loaded(&pool, &folder).await, photo::fingerprint(&world));
}

#[sqlx::test(migrations = false)]
async fn keeps_the_previous_save_when_one_fails_halfway(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("halfway");
    let mut world = two_regions();
    save(&pool, &folder.0, &mut world).await.expect("saved");
    let before = photo::fingerprint(&world);
    change(&mut world);
    // The database refuses the last row of the pass, after every file is written.
    sqlx::query("ALTER TABLE backup ADD CHECK (pass < 2 OR region_id IS DISTINCT FROM 2)")
        .execute(&pool)
        .await
        .expect("a constraint");

    let refused = save(&pool, &folder.0, &mut world).await;

    assert!(
        matches!(refused, Err(StoreError::Database(_))),
        "{refused:?}"
    );
    assert_eq!(loaded(&pool, &folder).await, before);
    assert!(!world.regions().all(sim::region::Region::is_saved));
}

#[sqlx::test(migrations = false)]
async fn ignores_the_half_written_file_a_crash_leaves(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("leftover");
    let mut world = two_regions();
    save(&pool, &folder.0, &mut world).await.expect("saved");
    fs::write(folder.0.join("core-abc.photo.1.tmp"), b"MVWC half").expect("written");

    assert_eq!(loaded(&pool, &folder).await, photo::fingerprint(&world));
}

#[sqlx::test(migrations = false)]
async fn refuses_a_damaged_or_missing_photo(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("damaged");
    save(&pool, &folder.0, &mut two_regions())
        .await
        .expect("saved");
    let file = folder.files_of("region-2-").pop().expect("a file");

    let mut bytes = fs::read(&file).expect("read");
    bytes.truncate(bytes.len() / 2);
    fs::write(&file, bytes).expect("written");
    let damaged = load(&pool, &folder.0).await;
    fs::remove_file(&file).expect("removed");
    let missing = load(&pool, &folder.0).await;

    assert!(
        matches!(damaged, Err(StoreError::Damaged(_))),
        "{damaged:?}"
    );
    assert!(
        matches!(missing, Err(StoreError::File { .. })),
        "{missing:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn refuses_to_save_over_the_save_of_another_program(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let folder = Folder::new("overtaken");
    let mut world = two_regions();
    save(&pool, &folder.0, &mut world).await.expect("saved");
    let mut other = load(&pool, &folder.0)
        .await
        .expect("readable")
        .expect("saved");
    change(&mut other);
    save(&pool, &folder.0, &mut other).await.expect("saved");

    let refused = save(&pool, &folder.0, &mut world).await;

    assert!(matches!(refused, Err(StoreError::Overtaken)), "{refused:?}");
    assert_eq!(loaded(&pool, &folder).await, photo::fingerprint(&other));
}
