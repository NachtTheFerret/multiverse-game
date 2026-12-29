use std::fs;
use std::path::Path;
use std::sync::Arc;

use protocol::view::{entity_view, summaries};

use sim::id::RegionId;
use sim::photo::fingerprint;
use sim::time::SECONDS_PER_DAY;
use tokio::time::advance;

use super::*;

const GAME_DAY: Duration = Duration::from_secs(100);

fn trial(saves: Option<Saves>) -> Arc<Live> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let file = content::read_folder(&folder).expect("readable files");
    let catalog = content::compile::compile(&file, &mut Default::default()).expect("sound");
    let mut world = World::new(1);
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    content::world::populate(&file, &catalog, region, now).expect("trial entities");
    Arc::new(Live::new(world, catalog, saves, GAME_DAY))
}

fn day(world: &World) -> u64 {
    world.now().seconds() / SECONDS_PER_DAY + 1
}

async fn today(live: &Live) -> u64 {
    day(&live.read().await.world)
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("live-{name}-{}", std::process::id()));
        // Left by an earlier run that had the same process number.
        let _ = fs::remove_dir_all(&folder);
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn saves(pool: &PgPool, folder: &Folder) -> Saves {
    Saves {
        pool: pool.clone(),
        folder: folder.0.clone(),
    }
}

async fn saved_day(pool: &PgPool, folder: &Folder) -> Option<u64> {
    let world = store::load(pool, &folder.0).await.expect("readable");
    world.as_ref().map(day)
}

fn mine(live: &mut Arc<Live>) -> &mut Live {
    Arc::get_mut(live).expect("not shared")
}

#[tokio::test]
async fn lets_one_day_go_by_on_a_step() {
    let live = trial(None);

    live.step().await;

    assert_eq!(today(&live).await, 2);
    assert_eq!(live.pace(), Pace::Paused);
}

// The clock is let run up to its next wait after each move of the time.
async fn wait(seconds_tenths: u32) {
    settle().await;
    for _ in 0..seconds_tenths {
        advance(Duration::from_millis(100)).await;
        settle().await;
    }
}

async fn settle() {
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn makes_the_days_go_by_at_the_pace_asked() {
    let live = trial(None);
    let clock = Arc::clone(&live);
    tokio::spawn(async move { clock.run().await });
    let mut days = Vec::new();

    for (pace, tenths) in [
        (Pace::Paused, 50),
        (Pace::Fast, 35),
        (Pace::Faster, 10),
        (Pace::Game, 2500),
        (Pace::Paused, 50),
    ] {
        live.set_pace(pace).await;
        wait(tenths).await;
        days.push(today(&live).await);
    }

    assert_eq!(days, [1, 4, 14, 16, 16]);
}

#[tokio::test(start_paused = true)]
async fn does_not_start_the_day_over_when_the_same_pace_is_asked_again() {
    let live = trial(None);
    let clock = Arc::clone(&live);
    tokio::spawn(async move { clock.run().await });

    for _ in 0..4 {
        live.set_pace(Pace::Fast).await;
        wait(6).await;
    }

    assert_eq!(today(&live).await, 3);
}

#[sqlx::test(migrations = false)]
async fn saves_each_day_of_a_world_at_rest(pool: PgPool) {
    store::migrate(&pool).await.expect("a new database");
    let folder = Folder::new("rest");
    let live = trial(Some(saves(&pool, &folder)));

    live.step().await;

    assert_eq!(saved_day(&pool, &folder).await, Some(2));
}

#[sqlx::test(migrations = false)]
async fn saves_a_running_world_every_few_seconds_and_when_paused(pool: PgPool) {
    store::migrate(&pool).await.expect("a new database");
    let folder = Folder::new("running");
    let live = trial(Some(saves(&pool, &folder)));
    let mut saved = Vec::new();
    // No clock runs: each day is asked for, as if it had.
    live.set_pace(Pace::Fast).await;

    live.step().await;
    saved.push(saved_day(&pool, &folder).await);
    tokio::time::pause();
    advance(SAVE_EVERY).await;
    tokio::time::resume();
    live.step().await;
    saved.push(saved_day(&pool, &folder).await);
    live.step().await;
    saved.push(saved_day(&pool, &folder).await);
    live.set_pace(Pace::Paused).await;
    saved.push(saved_day(&pool, &folder).await);

    assert_eq!(saved, [None, Some(3), Some(3), Some(4)]);
}

#[sqlx::test(migrations = false)]
async fn stops_time_when_the_world_cannot_be_saved(pool: PgPool) {
    store::migrate(&pool).await.expect("a new database");
    let folder = Folder::new("unsaved");
    // A file where the folder of the photos should be.
    fs::write(&folder.0, "").expect("a file");
    let live = trial(Some(saves(&pool, &folder)));
    let failures = live.failures();
    live.set_pace(Pace::Fast).await;
    tokio::time::pause();
    advance(SAVE_EVERY).await;
    tokio::time::resume();

    live.step().await;

    assert_eq!(live.pace(), Pace::Paused);
    assert!(failures.has_changed().expect("open"));
    fs::remove_file(&folder.0).expect("removed");
}

#[sqlx::test(migrations = false)]
async fn neither_saves_nor_goes_on_after_a_day_stopped_halfway(pool: PgPool) {
    store::migrate(&pool).await.expect("a new database");
    let folder = Folder::new("broken");
    let live = trial(Some(saves(&pool, &folder)));
    live.break_for_test().await;

    live.step().await;
    live.set_pace(Pace::Paused).await;

    assert_eq!(today(&live).await, 1);
    assert_eq!(saved_day(&pool, &folder).await, None);
}

#[sqlx::test(migrations = false)]
async fn gives_the_same_world_in_one_run_or_saved_and_started_again(pool: PgPool) {
    store::migrate(&pool).await.expect("a new database");
    let folder = Folder::new("again");
    let whole = trial(None);
    let first = trial(Some(saves(&pool, &folder)));
    for _ in 0..30 {
        whole.step().await;
    }
    for _ in 0..8 {
        first.step().await;
    }
    let world = store::load(&pool, &folder.0).await.expect("readable");
    let mut second = trial(None);
    mine(&mut second).state.get_mut().world = world.expect("saved");

    for _ in 8..30 {
        second.step().await;
    }

    let whole = fingerprint(&whole.read().await.world);
    assert_eq!(fingerprint(&second.read().await.world), whole);
    assert_ne!(fingerprint(&trial(None).read().await.world), whole);
}

// How many points the curve of Bo's anger holds.
async fn points(live: &Live) -> usize {
    let state = live.read().await;
    let entities = summaries(&state.world, &live.catalog);
    let bo = entities.iter().find(|e| e.name == "Bo").expect("Bo");
    let view = entity_view(&state.world, &live.catalog, &state.history, &bo.id).expect("seen");
    let anger = view
        .values
        .iter()
        .find(|v| v.name == "Colère")
        .expect("anger");
    anger.movement.history.len()
}

#[tokio::test]
async fn keeps_the_values_of_each_day_of_a_running_world() {
    let live = trial(None);
    let first = points(&live).await;

    for _ in 0..3 {
        live.step().await;
    }

    assert_eq!((first, points(&live).await), (1, 4));
}
