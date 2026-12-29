//! Adds the rows of the content files to the database. What is stored never changes: a new
//! profile is added, a changed one refuses the whole import.

use content::compile::{IdBook, Names, compile};
use content::files::File;
use sim::catalog::{Catalog, Rows};
use sim::id::Id;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};

use crate::StoreError;
use crate::catalog::{load_rows, stored};
use crate::text::word;

// Any number: it only has to be the same for every import.
const IMPORT_LOCK: i64 = 0x494d_504f_5254;

/// How many rows an import added.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Imported {
    /// New profiles.
    pub profiles: usize,
    /// New rows of every other table.
    pub others: usize,
}

/// Imports the files in one transaction: all of it, or nothing.
pub async fn import(pool: &PgPool, file: &File) -> Result<Imported, StoreError> {
    let mut transaction = pool.begin().await?;
    // Two imports at once would give the same identifier to two names.
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(IMPORT_LOCK)
        .execute(&mut *transaction)
        .await?;
    let mut rows = load_rows(&mut transaction).await?;
    let wanted = compile(file, &mut book(&rows))?;

    let mut changed = Vec::new();
    let changed = &mut changed;
    // A stored type may gain properties: what concerned it before still does.
    let mut gained = Vec::new();
    for new in wanted.types() {
        let Some(old) = rows.types.iter_mut().find(|old| old.id == new.id) else {
            continue;
        };
        if old.name == new.name && old.properties.is_subset(&new.properties) {
            let missing = new.properties.difference(&old.properties);
            gained.extend(missing.map(|&property| (new.id, property)));
            old.properties.clone_from(&new.properties);
        }
    }
    let added = Rows {
        types: new_rows(
            "profile type",
            wanted.types(),
            &rows.types,
            |r| (r.id, &r.name),
            changed,
        ),
        families: new_rows(
            "profile family",
            wanted.families(),
            &rows.families,
            |r| (r.id, &r.name),
            changed,
        ),
        properties: new_rows(
            "property",
            wanted.properties(),
            &rows.properties,
            |r| (r.id, &r.name),
            changed,
        ),
        tags: new_rows(
            "tag",
            wanted.tags(),
            &rows.tags,
            |r| (r.id, &r.name),
            changed,
        ),
        effects: new_rows(
            "effect",
            wanted.effects(),
            &rows.effects,
            |r| (r.id, &r.name),
            changed,
        ),
        links: new_rows(
            "link",
            wanted.links(),
            &rows.links,
            |r| (r.id, &r.name),
            changed,
        ),
        rules: match (&rows.rules, wanted.rules()) {
            (None, new) => new.cloned(),
            (Some(old), Some(new)) if old != new => {
                changed.push("the rules of the world".to_owned());
                None
            }
            (Some(_), _) => None,
        },
        triggers: new_rows(
            "trigger",
            wanted.triggers(),
            &rows.triggers,
            |r| (r.id, &r.name),
            changed,
        ),
        profiles: new_rows(
            "profile",
            wanted.profiles(),
            &rows.profiles,
            |r| (r.id, &r.name),
            changed,
        ),
    };
    if !changed.is_empty() {
        return Err(StoreError::Changed(std::mem::take(changed)));
    }
    let imported = Imported {
        profiles: added.profiles.len(),
        others: added.types.len()
            + added.families.len()
            + added.properties.len()
            + added.tags.len()
            + added.effects.len()
            + added.links.len()
            + added.triggers.len()
            + usize::from(added.rules.is_some())
            + gained.len(),
    };
    // The stored rows and the new ones must hold together, not only the files.
    rows.types.extend(added.types.iter().cloned());
    rows.families.extend(added.families.iter().cloned());
    rows.properties.extend(added.properties.iter().cloned());
    rows.tags.extend(added.tags.iter().cloned());
    rows.effects.extend(added.effects.iter().cloned());
    rows.links.extend(added.links.iter().cloned());
    rows.triggers.extend(added.triggers.iter().cloned());
    rows.rules = rows.rules.or_else(|| added.rules.clone());
    rows.profiles.extend(added.profiles.iter().cloned());
    Catalog::new(rows)?;

    insert(&mut transaction, &added).await?;
    // Last, as the properties must be there.
    let of_new_types = added.types.iter();
    let of_new_types =
        of_new_types.flat_map(|kind| kind.properties.iter().map(|&property| (kind.id, property)));
    for (kind, property) in of_new_types.chain(gained) {
        sqlx::query("INSERT INTO profile_type_property VALUES ($1, $2)")
            .bind(stored(kind))
            .bind(stored(property))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(imported)
}

// The names already stored keep their identifiers.
fn book(rows: &Rows) -> IdBook {
    fn keep<T, R>(names: &mut Names<T>, rows: &[R], key: impl Fn(&R) -> (Id<T>, &String)) {
        for row in rows {
            let (id, name) = key(row);
            names.keep(name.clone(), id);
        }
    }
    let mut book = IdBook::default();
    keep(&mut book.types, &rows.types, |r| (r.id, &r.name));
    keep(&mut book.families, &rows.families, |r| (r.id, &r.name));
    keep(&mut book.properties, &rows.properties, |r| (r.id, &r.name));
    keep(&mut book.tags, &rows.tags, |r| (r.id, &r.name));
    keep(&mut book.profiles, &rows.profiles, |r| (r.id, &r.name));
    keep(&mut book.effects, &rows.effects, |r| (r.id, &r.name));
    keep(&mut book.links, &rows.links, |r| (r.id, &r.name));
    keep(&mut book.triggers, &rows.triggers, |r| (r.id, &r.name));
    book
}

// The rows not stored yet. Those stored with other content are noted as changed.
fn new_rows<'a, T: Clone + PartialEq + 'a>(
    table: &str,
    wanted: impl Iterator<Item = &'a T>,
    stored: &[T],
    key: impl Fn(&T) -> (Id<T>, &String),
    changed: &mut Vec<String>,
) -> Vec<T> {
    let mut new = Vec::new();
    for row in wanted {
        let (id, name) = key(row);
        match stored.iter().find(|old| key(old).0 == id) {
            None => new.push(row.clone()),
            Some(old) if old != row => changed.push(format!("{table} {name}")),
            Some(_) => {}
        }
    }
    new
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
