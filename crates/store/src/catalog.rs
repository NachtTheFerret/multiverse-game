//! Reads the stored catalogue.

use std::collections::{BTreeMap, BTreeSet};

use sim::catalog::records::{
    Profile, ProfileFamily, ProfileTag, ProfileType, Property, PropertyRule, Tag,
};
use sim::catalog::{Catalog, Rows};
use sim::id::Id;
use sim::value::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row};

use crate::StoreError;
use crate::text::read;

/// The stored catalogue, checked again as it is read.
pub async fn load_catalog(pool: &PgPool) -> Result<Catalog, StoreError> {
    // One snapshot for every table: an import finishing meanwhile must not be half seen.
    let mut transaction = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let rows = load_rows(&mut transaction).await?;
    transaction.commit().await?;
    Ok(Catalog::new(rows)?)
}

// The 64 bits of an identifier are stored as they are.
pub(crate) fn stored<T>(id: Id<T>) -> i64 {
    id.bits().cast_signed()
}

fn identifier<T>(stored: i64) -> Id<T> {
    Id::from_bits(stored.cast_unsigned())
}

pub(crate) async fn load_rows(connection: &mut PgConnection) -> Result<Rows, StoreError> {
    let mut rows = Rows::default();
    let mut properties: BTreeMap<i64, BTreeSet<Id<Property>>> = BTreeMap::new();
    for row in sqlx::query("SELECT type_id, property_id FROM profile_type_property")
        .fetch_all(&mut *connection)
        .await?
    {
        properties
            .entry(row.try_get("type_id")?)
            .or_default()
            .insert(identifier(row.try_get("property_id")?));
    }
    for row in sqlx::query("SELECT id, name FROM profile_type ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        let id: i64 = row.try_get("id")?;
        rows.types.push(ProfileType {
            id: identifier(id),
            name: row.try_get("name")?,
            properties: properties.remove(&id).unwrap_or_default(),
        });
    }
    for row in sqlx::query("SELECT id, type_id, name FROM profile_family ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        rows.families.push(ProfileFamily {
            id: identifier(row.try_get("id")?),
            type_id: identifier(row.try_get("type_id")?),
            name: row.try_get("name")?,
        });
    }
    for row in sqlx::query("SELECT * FROM property ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        let value = |column: &str| row.try_get(column).map(Value::from_thousandths);
        rows.properties.push(Property {
            id: identifier(row.try_get("id")?),
            name: row.try_get("name")?,
            kind: read(row.try_get("kind")?)?,
            carried_by: read(row.try_get("carried_by")?)?,
            default_min: value("default_min")?,
            default_max: value("default_max")?,
            default_speed: value("default_speed")?,
            reference: value("reference")?,
        });
    }
    for row in sqlx::query("SELECT id, name FROM tag ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        rows.tags.push(Tag {
            id: identifier(row.try_get("id")?),
            name: row.try_get("name")?,
        });
    }
    let mut tags: BTreeMap<i64, Vec<ProfileTag>> = BTreeMap::new();
    for row in sqlx::query("SELECT * FROM profile_tag ORDER BY profile_id, tag_id")
        .fetch_all(&mut *connection)
        .await?
    {
        tags.entry(row.try_get("profile_id")?)
            .or_default()
            .push(ProfileTag {
                tag_id: identifier(row.try_get("tag_id")?),
                gesture: read(row.try_get("gesture")?)?,
                visibility: read(row.try_get("visibility")?)?,
            });
    }
    for row in sqlx::query("SELECT * FROM profile ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        let id: i64 = row.try_get("id")?;
        let values: Json<BTreeMap<Id<Property>, PropertyRule>> = row.try_get("values")?;
        rows.profiles.push(Profile {
            id: identifier(id),
            name: row.try_get("name")?,
            type_id: identifier(row.try_get("type_id")?),
            family_id: row.try_get::<Option<i64>, _>("family_id")?.map(identifier),
            parent_id: row.try_get::<Option<i64>, _>("parent_id")?.map(identifier),
            values: values.0,
            tags: tags.remove(&id).unwrap_or_default(),
        });
    }
    Ok(rows)
}
