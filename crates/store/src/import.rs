//! Writes the settings of the content files to the database: rows are added and changed, and
//! removed only when asked. Each set of settings is kept, and nothing is written that the living
//! world could not run under.

use std::collections::BTreeMap;

use content::compile::{IdBook, Names, compile};
use content::files::File;
use sim::catalog::{Catalog, Rows};
use sim::id::Id;
use sim::world::World;
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

use crate::StoreError;
use crate::catalog::{load_rows, stored};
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

/// Imports the files in one transaction: all of it, or nothing. A stored row that the files no
/// longer hold is taken away only if `remove` is asked. `world` is the living one, if any: the
/// new settings must still allow all it uses.
pub async fn import(
    pool: &PgPool,
    file: &File,
    remove: bool,
    world: Option<&World>,
) -> Result<Imported, StoreError> {
    let mut transaction = pool.begin().await?;
    // Two imports at once would give the same identifier to two names.
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(IMPORT_LOCK)
        .execute(&mut *transaction)
        .await?;
    let old = load_rows(&mut transaction).await?;
    let past: Vec<Json<Rows>> =
        sqlx::query_scalar("SELECT settings FROM catalog_version ORDER BY version")
            .fetch_all(&mut *transaction)
            .await?;
    // A name keeps its identifier even once removed: what remembers it must not meet another.
    let mut names = IdBook::default();
    for version in &past {
        book(&mut names, &version.0);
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
        .flat_map(World::regions)
        .flat_map(|region| region.unfit(&before, &after))
        .collect();
    if !problems.is_empty() {
        return Err(StoreError::InUse(problems));
    }
    if !report.is_new_version() {
        return Ok(std::mem::take(report));
    }

    let time = world.map_or(0, |world| world.now().seconds().cast_signed());
    // A database filled before versions were kept: what it held is the first.
    if past.is_empty() && !old.types.is_empty() {
        record(&mut transaction, time, &old, &Imported::default()).await?;
    }
    record(&mut transaction, time, &rows, report).await?;
    replace(&mut transaction, &rows).await?;
    transaction.commit().await?;
    Ok(std::mem::take(report))
}

async fn record(
    connection: &mut PgConnection,
    time: i64,
    settings: &Rows,
    report: &Imported,
) -> Result<(), StoreError> {
    let changes = BTreeMap::from([("changed", &report.changed), ("removed", &report.removed)]);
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
            sqlx::query("INSERT INTO profile_type_property VALUES ($1, $2)")
                .bind(stored(kind.id))
                .bind(stored(property))
                .execute(&mut *connection)
                .await?;
        }
    }
    Ok(())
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
        sqlx::query("INSERT INTO property VALUES ($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(word(&row.kind))
            .bind(word(&row.carried_by))
            .bind(row.default_min.thousandths())
            .bind(row.default_max.thousandths())
            .bind(row.default_speed.thousandths())
            .bind(row.reference.thousandths())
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
        sqlx::query("INSERT INTO trigger VALUES ($1, $2, $3, $4, $5)")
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
        sqlx::query("INSERT INTO effect VALUES ($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(&row.exclusive_family)
            .bind(i32::from(row.strength))
            // Content gives days as 32 bits: their seconds always fit.
            .bind(row.duration.map(u64::cast_signed))
            .bind(word(&row.tag_mode))
            .bind(Json(&row.modifiers))
            .bind(Json(&row.actions))
            .execute(&mut *connection)
            .await?;
        for &tag in &row.tags {
            sqlx::query("INSERT INTO effect_tag VALUES ($1, $2)")
                .bind(stored(row.id))
                .bind(stored(tag))
                .execute(&mut *connection)
                .await?;
        }
    }
    for row in &rows.links {
        sqlx::query("INSERT INTO link VALUES ($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(stored(row.intensity_property_id))
            .bind(row.sensitivity_property_id.map(stored))
            .bind(stored(row.changed_property_id))
            .bind(row.coefficient.thousandths())
            .bind(word(&row.scope))
            .bind(row.replaces_copy)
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
        sqlx::query("INSERT INTO profile VALUES ($1, $2, $3, $4, $5, $6, $7)")
            .bind(stored(row.id))
            .bind(&row.name)
            .bind(stored(row.type_id))
            .bind(row.family_id.map(stored))
            .bind(row.parent_id.map(stored))
            .bind(Json(&row.values))
            .bind(row.trigger_id.map(stored))
            .execute(&mut *connection)
            .await?;
    }
    // After every profile, so that each one exists.
    for row in &rows.profiles {
        for &effect in &row.effects {
            sqlx::query("INSERT INTO profile_effect VALUES ($1, $2)")
                .bind(stored(row.id))
                .bind(stored(effect))
                .execute(&mut *connection)
                .await?;
        }
        for tag in &row.tags {
            sqlx::query("INSERT INTO profile_tag VALUES ($1, $2, $3, $4)")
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
