//! The import against a real PostgreSQL: each test gets a database of its own.

use std::path::Path;

use content::files::File;
use content::{parse, read_folder};
use sqlx::PgPool;
use store::{Imported, StoreError, import, load_catalog, migrate, open};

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
    import(pool, &trial()).await.expect("the trial content")
}

#[sqlx::test(migrations = false)]
async fn gives_back_the_catalogue_it_was_given(pool: PgPool) {
    ready(&pool).await;

    let stored = load_catalog(&pool).await.expect("a sound catalogue");

    let written = content::compile::compile(&trial(), &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
}

#[sqlx::test(migrations = false)]
async fn duplicates_nothing_when_importing_twice(pool: PgPool) {
    let first = ready(&pool).await;

    let second = import(&pool, &trial()).await.expect("the same content");

    assert_eq!(first.profiles, 7);
    assert_eq!(second, Imported::default());
}

#[sqlx::test(migrations = false)]
async fn adds_a_new_profile_and_keeps_the_others(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");

    let added = import(&pool, &trial_with(EXTRA)).await.expect("one more");

    assert_eq!(
        added,
        Imported {
            profiles: 1,
            others: 0
        }
    );
    let after = load_catalog(&pool).await.expect("stored");
    assert!(before.profiles().all(|p| after.profile(p.id) == Some(p)));
}

#[sqlx::test(migrations = false)]
async fn never_changes_a_stored_profile_and_adds_nothing_then(pool: PgPool) {
    ready(&pool).await;
    let before = load_catalog(&pool).await.expect("stored");
    let mut changed = trial_with(EXTRA);
    let elf = changed.profile.iter_mut().find(|p| p.name == "Elfe");
    elf.expect("the elf").values.remove("Agilité");

    let refused = import(&pool, &changed).await;

    assert!(
        matches!(&refused, Err(StoreError::Changed(names)) if names == &["profile Elfe".to_owned()]),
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
         [[profile_type]]\nname = \"lieu\"\nproperties = [\"Piété\"]\n[[profile]]\nname = \"Désert\"\ntype = \"lieu\"\n",
    );

    let refused = import(&pool, &second_root.expect("well written")).await;

    assert!(
        matches!(refused, Err(StoreError::Catalog(_))),
        "{refused:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn lets_two_imports_at_once_add_each_row_once(pool: PgPool) {
    migrate(&pool).await.expect("a new database");

    let file = trial();
    let (first, second) = tokio::join!(import(&pool, &file), import(&pool, &file));

    let added = first.expect("imported").profiles + second.expect("imported").profiles;
    assert_eq!(added, 7);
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
async fn lets_a_stored_type_gain_a_property_and_never_lose_one(pool: PgPool) {
    ready(&pool).await;
    let mut wider = trial();
    let place = wider.profile_type.iter_mut().find(|t| t.name == "lieu");
    place.expect("places").properties.push("Colère".to_owned());

    let added = import(&pool, &wider).await.expect("one more property");
    let narrower = import(&pool, &trial()).await;

    assert_eq!(added.others, 1);
    assert!(
        matches!(&narrower, Err(StoreError::Changed(names)) if names == &["profile type lieu".to_owned()]),
        "{narrower:?}"
    );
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

[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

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

    import(&pool, &trial_with(extra))
        .await
        .expect("one effect more");
    let again = import(&pool, &trial_with(extra))
        .await
        .expect("the same content");

    let stored = load_catalog(&pool).await.expect("stored");
    let written = content::compile::compile(&trial_with(extra), &mut Default::default());
    assert_eq!(stored, written.expect("a sound catalogue"));
    assert_eq!(again, Imported::default());

    let other = extra
        .replace("coefficient = -5", "coefficient = 5")
        .replace("resistance = 125", "resistance = 150");
    let changed = import(&pool, &trial_with(&other)).await;

    assert!(
        matches!(&changed, Err(StoreError::Changed(names))
            if names == &["link Essai".to_owned(), "the rules of the world".to_owned()]),
        "{changed:?}"
    );
}
