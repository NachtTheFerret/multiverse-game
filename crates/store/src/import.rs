//! Writes the settings of the content files to the database: rows are added and changed, and
//! removed only when asked. Each set of settings is kept, and nothing is written that the living
//! world could not run under.

use std::collections::BTreeMap;
use std::path::Path;

use content::compile::{IdBook, Names, compile};
use content::files::File;
use serde::Deserialize;
use sim::catalog::{Catalog, Rows};
use sim::id::Id;
use sim::world::World;
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, Postgres, Transaction};

use crate::StoreError;
use crate::catalog::{load_rows, stored};
use crate::photos::save_in;
use crate::text::word;

// Any number: it only has to be the same for every import.
const IMPORT_LOCK: i64 = 0x494d_504f_5254;

/// What an import did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Imported {
    /// New profiles.
    pub profiles: usize,
    /// New rows of every other table.
    pub others: usize,
    /// The names of all the new rows.
    pub added: Vec<String>,
    /// Rows that now read otherwise.
    pub changed: Vec<String>,
    /// Rows taken away.
    pub removed: Vec<String>,
    /// Stored rows the files no longer hold, left as they are.
    pub kept: Vec<String>,
}

impl Imported {
    /// Whether the settings are no longer those of before.
    pub fn is_new_version(&self) -> bool {
        self.profiles + self.others + self.changed.len() + self.removed.len() > 0
    }
}

/// An import checked and written, that counts only once committed.
pub struct Pending {
    transaction: Transaction<'static, Postgres>,
    catalog: Catalog,
    report: Imported,
}

impl Pending {
    /// The catalogue as it will be.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// What the import does.
    pub fn report(&self) -> &Imported {
        &self.report
    }

    /// Writes the settings.
    pub async fn commit(self) -> Result<Imported, StoreError> {
        self.transaction.commit().await?;
        Ok(self.report)
    }

    /// Writes the settings and saves `world` together, or neither: a save made meanwhile by a
    /// running server refuses both.
    pub async fn commit_with(
        mut self,
        folder: &Path,
        world: &mut World,
    ) -> Result<Imported, StoreError> {
        let saved = save_in(&mut self.transaction, folder, world).await?;
        let report = self.commit().await?;
        world.mark_saved(saved.pass.cast_unsigned());
        Ok(report)
    }
}

/// Imports the files in one transaction: all of it, or nothing. See [`prepare`].
pub async fn import(
    pool: &PgPool,
    file: &File,
    remove: bool,
    world: Option<&World>,
) -> Result<Imported, StoreError> {
    prepare(pool, file, remove, world).await?.commit().await
}

/// Checks the files against what is stored and writes them in a transaction left open. A stored
/// row that the files no longer hold is taken away only if `remove` is asked. `world` is the
/// living one, if any: the new settings must still allow all it uses.
pub async fn prepare(
    pool: &PgPool,
    file: &File,
    remove: bool,
    world: Option<&World>,
) -> Result<Pending, StoreError> {
    let mut transaction = pool.begin().await?;
    // Two imports at once would give the same identifier to two names.
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(IMPORT_LOCK)
        .execute(&mut *transaction)
        .await?;
    let old = load_rows(&mut transaction).await?;
    let past: Vec<Json<PastNames>> =
        sqlx::query_scalar("SELECT settings FROM catalog_version ORDER BY version")
            .fetch_all(&mut *transaction)
            .await?;
    // A name keeps its identifier even once removed: what remembers it must not meet another.
    let mut names = IdBook::default();
    for version in &past {
        version.0.book(&mut names);
    }
    book(&mut names, &old);
    let wanted = compile(file, &mut names)?;

    let before = Catalog::new(old.clone())?;
    let mut report = Imported::default();
    let report = &mut report;
    let rows = Rows {
        types: merge(
            "profile type",
            wanted.types().cloned().collect(),
            old.types.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        families: merge(
            "profile family",
            wanted.families().cloned().collect(),
            old.families.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        properties: merge(
            "property",
            wanted.properties().cloned().collect(),
            old.properties.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        tags: merge(
            "tag",
            wanted.tags().cloned().collect(),
            old.tags.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        effects: merge(
            "effect",
            wanted.effects().cloned().collect(),
            old.effects.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        links: merge(
            "link",
            wanted.links().cloned().collect(),
            old.links.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        triggers: merge(
            "trigger",
            wanted.triggers().cloned().collect(),
            old.triggers.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        profiles: merge(
            "profile",
            wanted.profiles().cloned().collect(),
            old.profiles.clone(),
            |r| (r.id, &r.name),
            remove,
            report,
        ),
        rules: match (&old.rules, wanted.rules()) {
            (None, Some(new)) => {
                report.others += 1;
                report.added.push("the rules of the world".to_owned());
                Some(new.clone())
            }
            (Some(had), Some(new)) => {
                if had != new {
                    report.changed.push("the rules of the world".to_owned());
                }
                Some(new.clone())
            }
            // Files without rules say nothing of them.
            (had, None) => had.clone(),
        },
    };
    let after = Catalog::new(rows.clone())?;
    let problems: Vec<_> = world
        .into_iter()
        .flat_map(|world| world.unfit(&before, &after))
        .collect();
    if !problems.is_empty() {
        return Err(StoreError::InUse(problems));
    }
    if report.is_new_version() {
        let time = world.map_or(0, |world| world.now().seconds().cast_signed());
        // A database filled before versions were kept: what it held is the first.
        if past.is_empty() && !old.types.is_empty() {
            record(&mut transaction, time, &old, &Imported::default()).await?;
        }
        record(&mut transaction, time, &rows, report).await?;
        replace(&mut transaction, &rows).await?;
    }
    Ok(Pending {
        transaction,
        catalog: after,
        report: std::mem::take(report),
    })
}

async fn record(
    connection: &mut PgConnection,
    time: i64,
    settings: &Rows,
    report: &Imported,
) -> Result<(), StoreError> {
    let changes = BTreeMap::from([
        ("added", &report.added),
        ("changed", &report.changed),
        ("removed", &report.removed),
    ]);
    sqlx::query("INSERT INTO catalog_version (world_time, settings, changes) VALUES ($1, $2, $3)")
        .bind(time)
        .bind(Json(settings))
        .bind(Json(changes))
        .execute(connection)
        .await?;
    Ok(())
}

// Writes every table again: a changed row and a removed one need nothing of their own.
async fn replace(connection: &mut PgConnection, rows: &Rows) -> Result<(), StoreError> {
    // In the reverse order of the references between the tables.
    for table in [
        "profile_tag",
        "profile_effect",
        "effect_tag",
        "profile_type_property",
        "world_rules",
        "link",
        "profile",
        "effect",
        "trigger",
        "tag",
        "property",
        "profile_family",
        "profile_type",
    ] {
        sqlx::query(AssertSqlSafe(format!("DELETE FROM {table}")))
            .execute(&mut *connection)
            .await?;
    }
    insert(connection, rows).await?;
    // Last, as the properties must be there.
    for kind in &rows.types {
        for &property in &kind.properties {
            sqlx::query("INSERT INTO profile_type_property (type_id, property_id) VALUES ($1, $2)")
                .bind(stored(kind.id))
                .bind(stored(property))
                .execute(&mut *connection)
                .await?;
        }
    }
    Ok(())
}

// A row of any version, read by its identifier and name only: a record that gains a field must
// not make the older versions unreadable.
#[derive(Deserialize)]
struct Named {
    id: u64,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PastNames {
    types: Vec<Named>,
    families: Vec<Named>,
    properties: Vec<Named>,
    tags: Vec<Named>,
    profiles: Vec<Named>,
    effects: Vec<Named>,
    links: Vec<Named>,
    triggers: Vec<Named>,
}

impl PastNames {
    fn book(&self, book: &mut IdBook) {
        fn keep<T>(names: &mut Names<T>, rows: &[Named]) {
            for row in rows {
                names.keep(row.name.clone(), Id::from_bits(row.id));
            }
        }
        keep(&mut book.types, &self.types);
        keep(&mut book.families, &self.families);
        keep(&mut book.properties, &self.properties);
        keep(&mut book.tags, &self.tags);
        keep(&mut book.profiles, &self.profiles);
        keep(&mut book.effects, &self.effects);
        keep(&mut book.links, &self.links);
        keep(&mut book.triggers, &self.triggers);
    }
}

// The names already stored keep their identifiers.
fn book(book: &mut IdBook, rows: &Rows) {
    fn keep<T, R>(names: &mut Names<T>, rows: &[R], key: impl Fn(&R) -> (Id<T>, &String)) {
        for row in rows {
            let (id, name) = key(row);
            names.keep(name.clone(), id);
        }
    }
    keep(&mut book.types, &rows.types, |r| (r.id, &r.name));
    keep(&mut book.families, &rows.families, |r| (r.id, &r.name));
    keep(&mut book.properties, &rows.properties, |r| (r.id, &r.name));
    keep(&mut book.tags, &rows.tags, |r| (r.id, &r.name));
    keep(&mut book.profiles, &rows.profiles, |r| (r.id, &r.name));
    keep(&mut book.effects, &rows.effects, |r| (r.id, &r.name));
    keep(&mut book.links, &rows.links, |r| (r.id, &r.name));
    keep(&mut book.triggers, &rows.triggers, |r| (r.id, &r.name));
}

// Takes what the files say for the rows they name, and what is stored for the others.
fn merge<T: PartialEq>(
    table: &str,
    wanted: Vec<T>,
    stored: Vec<T>,
    key: impl Fn(&T) -> (Id<T>, &String),
    remove: bool,
    report: &mut Imported,
) -> Vec<T> {
    let mut wanted: BTreeMap<_, _> = wanted.into_iter().map(|row| (key(&row).0, row)).collect();
    let mut merged = Vec::new();
    for old in stored {
        let (id, name) = key(&old);
        let name = format!("{table} {name}");
        match wanted.remove(&id) {
            Some(new) => {
                if new != old {
                    report.changed.push(name);
                }
                merged.push(new);
            }
            None if remove => report.removed.push(name),
            None => {
                report.kept.push(name);
                merged.push(old);
            }
        }
    }
    for new in wanted.into_values() {
        report.added.push(format!("{table} {}", key(&new).1));
        if table == "profile" {
            report.profiles += 1;
        } else {
            report.others += 1;
        }
        merged.push(new);
    }
    merged
}

// In the order of the references between the tables.
async fn insert(connection: &mut PgConnection, rows: &Rows) -> Result<(), StoreError> {
    for row in &rows.types {
        sqlx::query("INSERT INTO profile_type (id, name) VALUES ($1, $2)")
            .bind(stored(row.id))
            .bind(&row.name)
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.families {
        sqlx::query("INSERT INTO profile_family (id, type_id, name) VALUES ($1, $2, $3)")
            .bind(stored(row.id))
            .bind(stored(row.type_id))
            .bind(&row.name)
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.properties {
        sqlx::query("INSERT INTO property (id, name, kind, carried_by, default_min, default_max, default_speed, reference, pacing, splits_groups) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(word(&row.kind))
            .bind(word(&row.carried_by))
            .bind(row.default_min.thousandths())
            .bind(row.default_max.thousandths())
            .bind(row.default_speed.thousandths())
            .bind(row.reference.thousandths())
            .bind(Json(&row.pacing))
            .bind(row.splits_groups)
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.tags {
        sqlx::query("INSERT INTO tag (id, name) VALUES ($1, $2)")
            .bind(stored(row.id))
            .bind(&row.name)
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.triggers {
        sqlx::query("INSERT INTO trigger (id, name, conditions, chance, cooldown) VALUES ($1, $2, $3, $4, $5)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(Json(&row.conditions))
            .bind(i32::from(row.chance))
            // Content gives days as 32 bits: their seconds always fit.
            .bind(row.cooldown.cast_signed())
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.effects {
        sqlx::query("INSERT INTO effect (id, name, exclusive_family, strength, duration, tag_mode, modifiers, actions, reach) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(&row.exclusive_family)
            .bind(i32::from(row.strength))
            // Content gives days as 32 bits: their seconds always fit.
            .bind(row.duration.map(u64::cast_signed))
            .bind(word(&row.tag_mode))
            .bind(Json(&row.modifiers))
            .bind(Json(&row.actions))
            .bind(word(&row.reach))
            .execute(&mut *connection)
            .await?;
        for &tag in &row.tags {
            sqlx::query("INSERT INTO effect_tag (effect_id, tag_id) VALUES ($1, $2)")
                .bind(stored(row.id))
                .bind(stored(tag))
                .execute(&mut *connection)
                .await?;
        }
    }
    for row in &rows.links {
        sqlx::query("INSERT INTO link (id, name, intensity_property_id, sensitivity_property_id, changed_property_id, coefficient, scope, replaces_copy, wear, response, place_property_id, here) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(stored(row.intensity_property_id))
            .bind(row.sensitivity_property_id.map(stored))
            .bind(stored(row.changed_property_id))
            .bind(row.coefficient.thousandths())
            .bind(word(&row.scope))
            .bind(row.replaces_copy)
            .bind(row.wear.as_ref().map(Json))
            .bind(word(&row.response))
            .bind(row.place_property_id.map(stored))
            .bind(row.here)
            .execute(&mut *connection)
            .await?;
    }
    if let Some(rules) = &rows.rules {
        sqlx::query("INSERT INTO world_rules (rules) VALUES ($1)")
            .bind(Json(rules))
            .execute(&mut *connection)
            .await?;
    }
    for row in &rows.profiles {
        sqlx::query("INSERT INTO profile (id, name, type_id, family_id, parent_id, values, trigger_id, aims, kept, rooms) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(stored(row.type_id))
            .bind(row.family_id.map(stored))
            .bind(row.parent_id.map(stored))
            .bind(Json(&row.values))
            .bind(row.trigger_id.map(stored))
            .bind(row.aims)
            .bind(row.kept)
            .bind(Json(&row.rooms))
            .execute(&mut *connection)
            .await?;
    }
    // After every profile, so that each one exists.
    for row in &rows.profiles {
        for &effect in &row.effects {
            sqlx::query("INSERT INTO profile_effect (profile_id, effect_id) VALUES ($1, $2)")
                .bind(stored(row.id))
                .bind(stored(effect))
                .execute(&mut *connection)
                .await?;
        }
        for tag in &row.tags {
            sqlx::query("INSERT INTO profile_tag (profile_id, tag_id, gesture, visibility) VALUES ($1, $2, $3, $4)")
                .bind(stored(row.id))
                .bind(stored(tag.tag_id))
                .bind(word(&tag.gesture))
                .bind(word(&tag.visibility))
                .execute(&mut *connection)
                .await?;
        }
    }
    Ok(())
}
