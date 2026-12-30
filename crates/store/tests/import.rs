//! The import against a real PostgreSQL: each test gets a database of its own.

use std::path::Path;

use content::files::File;
use content::{parse, read_folder};
use sim::catalog::{Catalog, Rows};
use sim::id::RegionId;
use sim::world::World;
use sqlx::PgPool;
use sqlx::types::Json;
use store::{Imported, StoreError, import, load, load_catalog, migrate, open, prepare, save};

const EXTRA: &str = r#"
[[profile]]
name = "Nain"
type = "personnage"
parent = "Personnage"
values = { "Robustesse" = { base = 13 } }
"#;

fn trial() -> File {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    read_folder(&folder).expect("readable files")
}

fn trial_with(extra: &str) -> File {
    let mut file = trial();
    file.append(parse(extra).expect("well written"));
    file
}

async fn ready(pool: &PgPool) -> Imported {
    migrate(pool).await.expect("a new database");
    import(pool, &trial(), false, None)
        .await
        .expect("the trial content")
}

#[sqlx::test(migrations = false)]
async fn gives_back_the_catalogue_it_was_given(pool: PgPool) {
    ready(&pool).await;

    let stored = load_catalog(&pool).await.expect("a sound catalogue");

    let written = content::compile::compile(&trial(), &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
}

#[sqlx::test(migrations = false)]
async fn keeps_that_a_link_is_gradual(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let file = trial_with(
        "[[link]]\nname = \"essai progressif\"\nfrom = \"Colère\"\nto = \"Colère\"\n\
         coefficient = 1\nscope = \"contacts\"\nresponse = \"gradual\"\n",
    );
    import(&pool, &file, false, None).await.expect("imported");

    let stored = load_catalog(&pool).await.expect("a sound catalogue");

    let written = content::compile::compile(&file, &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
}

#[sqlx::test(migrations = false)]
async fn duplicates_nothing_when_importing_twice(pool: PgPool) {
    let first = ready(&pool).await;

    let second = import(&pool, &trial(), false, None)
        .await
        .expect("the same content");

    assert_eq!(first.profiles, 29);
    assert_eq!(second, Imported::default());
}

#[sqlx::test(migrations = false)]
async fn adds_a_new_profile_and_keeps_the_others(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");

    let added = import(&pool, &trial_with(EXTRA), false, None)
        .await
        .expect("one more");

    assert_eq!(
        added,
        Imported {
            profiles: 1,
            added: vec!["profile Nain".to_owned()],
            ..Imported::default()
        }
    );
    let after = load_catalog(&pool).await.expect("stored");
    assert!(before.profiles().all(|p| after.profile(p.id) == Some(p)));
}

#[sqlx::test(migrations = false)]
async fn changes_a_stored_profile_and_keeps_both_settings(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    let mut changed = trial();
    let elf = changed.profile.iter_mut().find(|p| p.name == "Elfe");
    elf.expect("the elf").values.remove("Agilité");

    let done = import(&pool, &changed, false, None).await.expect("changed");

    assert_eq!(done.changed, ["profile Elfe"]);
    let after = load_catalog(&pool).await.expect("stored");
    assert_ne!(after, before);
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM catalog_version")
        .fetch_one(&pool)
        .await
        .expect("counted");
    assert_eq!(versions, 2);
}

#[sqlx::test(migrations = false)]
async fn takes_a_row_away_only_when_asked(pool: PgPool) {
    ready(&pool).await;
    import(&pool, &trial_with(EXTRA), false, None)
        .await
        .expect("one more");

    let kept = import(&pool, &trial(), false, None).await.expect("same");
    let gone = import(&pool, &trial(), true, None).await.expect("removed");

    assert_eq!(kept.kept, ["profile Nain"]);
    assert!(!kept.is_new_version());
    assert_eq!(gone.removed, ["profile Nain"]);
    let after = load_catalog(&pool).await.expect("stored");
    assert!(after.profiles().all(|row| row.name != "Nain"));
}

#[sqlx::test(migrations = false)]
async fn writes_nothing_that_would_take_from_the_world_what_it_uses(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    let mut world = World::new(1);
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    content::world::populate(&trial(), &before, region, now).expect("entities");
    let mut without = trial();
    without.profile.retain(|row| row.name != "Elfe");
    without.entity.retain(|row| row.profile != "Elfe");

    let refused = import(&pool, &without, true, Some(&world)).await;

    assert!(
        matches!(&refused, Err(StoreError::InUse(problems))
            if problems == &["profile Elfe is still used by Aria".to_owned()]),
        "{refused:?}"
    );
    assert_eq!(load_catalog(&pool).await.expect("stored"), before);
}

#[sqlx::test(migrations = false)]
async fn refuses_files_that_do_not_hold_with_what_is_stored(pool: PgPool) {
    ready(&pool).await;
    // These files are sound alone, and give a second root to a stored type.
    let second_root = parse(
        "[[property]]\nname = \"Piété\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100\nspeed = 4\n\
         [[property]]\nname = \"Militarisme\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100\nspeed = 4\n\
         [[profile_type]]\nname = \"lieu\"\nproperties = [\"Piété\", \"Militarisme\"]\n[[profile]]\nname = \"Désert\"\ntype = \"lieu\"\n",
    );

    let refused = import(&pool, &second_root.expect("well written"), false, None).await;

    assert!(
        matches!(refused, Err(StoreError::Catalog(_))),
        "{refused:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn lets_two_imports_at_once_add_each_row_once(pool: PgPool) {
    migrate(&pool).await.expect("a new database");

    let file = trial();
    let (first, second) = tokio::join!(
        import(&pool, &file, false, None),
        import(&pool, &file, false, None)
    );

    let added = first.expect("imported").profiles + second.expect("imported").profiles;
    assert_eq!(added, 29);
}

#[tokio::test]
async fn says_so_when_the_database_cannot_be_reached() {
    let refused = open("postgres://postgres:postgres@127.0.0.1:1/nowhere").await;

    assert!(
        matches!(refused, Err(StoreError::Database(_))),
        "{refused:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn lets_a_stored_type_gain_and_lose_a_property(pool: PgPool) {
    ready(&pool).await;
    let mut wider = trial();
    let place = wider.profile_type.iter_mut().find(|t| t.name == "lieu");
    place.expect("places").properties.push("Colère".to_owned());

    let gained = import(&pool, &wider, false, None).await.expect("one more");
    let lost = import(&pool, &trial(), false, None)
        .await
        .expect("one less");

    assert_eq!(gained.changed, ["profile type lieu"]);
    assert_eq!(lost.changed, ["profile type lieu"]);
}

#[sqlx::test(migrations = false)]
async fn gives_back_effects_links_and_world_rules(pool: PgPool) {
    ready(&pool).await;
    let extra = r#"
[[effect]]
name = "Essai"
family = "essai"
strength = 3
days = 2
needs = "any"
tags = ["vivant"]
add = { "Agilité" = 4 }
percent = { "Agilité" = 10 }

[[profile]]
name = "Nain"
type = "personnage"
parent = "Personnage"
effects = ["Essai"]

[[link]]
name = "Essai"
from = "Piété"
to = "Colère"
sensitivity = "Volonté"
coefficient = -5
scope = "contents"

[[link]]
name = "Essai copie"
from = "Piété"
to = "Piété"
days = 30
lasting = 40
recover_days = 90
theme = "essai"
days_property = "Volonté"
days_with = "shorter"
coefficient = 10
scope = "contents"
replaces_copy = true

[[trigger]]
name = "Essai"
when = [{ property = "Colère", at_least = 70 }, { on = "place", lacks = "vivant" }]
chance = 40
wait_days = 7

[[profile]]
name = "Éclat"
type = "personnage"
parent = "Personnage"
trigger = "Essai"
effects = ["Éclat"]

[[effect]]
name = "Éclat"
family = "éclat"
actions = [
    { change = "Colère", by = -20, lasting = true },
    { on = "present", with_tag = "vivant", add_profile = "Nain", degree = 30 },
]
"#;

    import(&pool, &trial_with(extra), false, None)
        .await
        .expect("one effect more");
    let again = import(&pool, &trial_with(extra), false, None)
        .await
        .expect("the same content");

    let stored = load_catalog(&pool).await.expect("stored");
    let written = content::compile::compile(&trial_with(extra), &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
    assert_eq!(again, Imported::default());

    let mut other = trial_with(&extra.replace("coefficient = -5", "coefficient = 5"));
    other.rules.as_mut().expect("the trial rules").resistance = 150;
    let done = import(&pool, &other, false, None).await.expect("changed");

    assert_eq!(done.changed, ["link Essai", "the rules of the world"]);
    let written = content::compile::compile(&other, &mut Default::default());
    assert_eq!(
        load_catalog(&pool).await.expect("stored"),
        written.expect("a sound catalogue")
    );
}

#[sqlx::test(migrations = false)]
async fn writes_neither_settings_nor_world_if_a_server_saved_meanwhile(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    let folder = std::env::temp_dir().join(format!("import-overtaken-{}", std::process::id()));
    let mut world = World::new(1);
    save(&pool, &folder, &mut world).await.expect("saved");
    let mut ours = load(&pool, &folder).await.expect("read").expect("a world");

    let pending = prepare(&pool, &trial_with(EXTRA), false, Some(&ours))
        .await
        .expect("sound");
    // The running server saves while the import is under way.
    save(&pool, &folder, &mut world).await.expect("saved");
    let refused = pending.commit_with(&folder, &mut ours).await;

    std::fs::remove_dir_all(&folder).expect("removed");
    assert!(matches!(refused, Err(StoreError::Overtaken)), "{refused:?}");
    assert_eq!(load_catalog(&pool).await.expect("stored"), before);
}

#[sqlx::test(migrations = false)]
async fn keeps_what_a_database_held_before_versions_as_the_first(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    // As a database filled before versions were kept.
    sqlx::query("DELETE FROM catalog_version")
        .execute(&pool)
        .await
        .expect("emptied");

    import(&pool, &trial_with(EXTRA), false, None)
        .await
        .expect("one more");

    let versions: Vec<Json<Rows>> =
        sqlx::query_scalar("SELECT settings FROM catalog_version ORDER BY version")
            .fetch_all(&pool)
            .await
            .expect("read");
    assert_eq!(versions.len(), 2);
    assert_eq!(Catalog::new(versions[0].0.clone()).expect("sound"), before);
}

// What remembers a removed row must never meet another under its identifier.
#[sqlx::test(migrations = false)]
async fn gives_a_name_put_back_the_identifier_it_had(pool: PgPool) {
    ready(&pool).await;
    let id_of = |catalog: &Catalog| catalog.profiles().find(|p| p.name == "Nain").map(|p| p.id);
    import(&pool, &trial_with(EXTRA), false, None)
        .await
        .expect("one more");
    let first = id_of(&load_catalog(&pool).await.expect("stored"));
    import(&pool, &trial(), true, None).await.expect("removed");
    let other = EXTRA.replace("Nain", "Geant");
    import(&pool, &trial_with(&other), false, None)
        .await
        .expect("another");

    import(&pool, &trial_with(EXTRA), false, None)
        .await
        .expect("put back");

    let again = id_of(&load_catalog(&pool).await.expect("stored"));
    assert!(first.is_some());
    assert_eq!(again, first);
}

#[sqlx::test(migrations = false)]
async fn reads_rules_written_before_pushes_could_wear(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    sqlx::query(
        "UPDATE world_rules SET rules = rules - 'revive' - 'most_lasting' - 'days_ratio' - 'day_factors'",
    )
    .execute(&pool)
    .await
    .expect("trimmed");

    assert_eq!(load_catalog(&pool).await.expect("stored"), before);
}

#[sqlx::test(migrations = false)]
async fn keeps_the_rooms_of_a_profile(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let file = trial_with(
        "[[profile_type]]\nname = \"essai\"\nproperties = []\n\
         [[profile]]\nname = \"essai lieu\"\ntype = \"essai\"\n\
         [[profile]]\nname = \"essai vaisseau\"\ntype = \"essai\"\nparent = \"essai lieu\"\n\
         rooms = [{ name = \"soute\", profile = \"essai lieu\" }]\n",
    );
    import(&pool, &file, false, None).await.expect("imported");

    let stored = load_catalog(&pool).await.expect("a sound catalogue");

    let written = content::compile::compile(&file, &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
}

#[sqlx::test(migrations = false)]
async fn keeps_whom_an_effect_reaches(pool: PgPool) {
    migrate(&pool).await.expect("a new database");
    let file = trial_with(
        "[[effect]]\nname = \"essai ici\"\nreaches = \"present\"\n\
         [[effect]]\nname = \"essai chez soi\"\nreaches = \"residents\"\n",
    );
    import(&pool, &file, false, None).await.expect("imported");

    let stored = load_catalog(&pool).await.expect("a sound catalogue");

    let written = content::compile::compile(&file, &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
}
