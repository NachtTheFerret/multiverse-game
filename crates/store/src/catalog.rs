//! Reads the stored catalogue.

use std::collections::{BTreeMap, BTreeSet};

use sim::catalog::records::{
    Action, Condition, Effect, Link, Modifier, Pacing, Profile, ProfileFamily, ProfileTag,
    ProfileType, Property, PropertyRule, Room, Rules, Tag, Trigger, Wear,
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
            pacing: row.try_get::<Json<Pacing>, _>("pacing")?.0,
            splits_groups: row.try_get("splits_groups")?,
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
    let mut needed: BTreeMap<i64, BTreeSet<Id<Tag>>> = BTreeMap::new();
    for row in sqlx::query("SELECT effect_id, tag_id FROM effect_tag")
        .fetch_all(&mut *connection)
        .await?
    {
        needed
            .entry(row.try_get("effect_id")?)
            .or_default()
            .insert(identifier(row.try_get("tag_id")?));
    }
    for row in sqlx::query("SELECT * FROM effect ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        let id: i64 = row.try_get("id")?;
        let name: String = row.try_get("name")?;
        let unreadable = |_| StoreError::Unreadable(name.clone());
        let strength: i32 = row.try_get("strength")?;
        let duration: Option<i64> = row.try_get("duration")?;
        let modifiers: Json<Vec<Modifier>> = row.try_get("modifiers")?;
        rows.effects.push(Effect {
            id: identifier(id),
            exclusive_family: row.try_get("exclusive_family")?,
            strength: u16::try_from(strength).map_err(unreadable)?,
            duration: duration
                .map(u64::try_from)
                .transpose()
                .map_err(unreadable)?,
            tag_mode: read(row.try_get("tag_mode")?)?,
            tags: needed.remove(&id).unwrap_or_default(),
            modifiers: modifiers.0,
            actions: row.try_get::<Json<Vec<Action>>, _>("actions")?.0,
            reach: read(row.try_get("reach")?)?,
            name,
        });
    }
    let mut effects: BTreeMap<i64, BTreeSet<Id<Effect>>> = BTreeMap::new();
    for row in sqlx::query("SELECT profile_id, effect_id FROM profile_effect")
        .fetch_all(&mut *connection)
        .await?
    {
        effects
            .entry(row.try_get("profile_id")?)
            .or_default()
            .insert(identifier(row.try_get("effect_id")?));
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
            effects: effects.remove(&id).unwrap_or_default(),
            trigger_id: row.try_get::<Option<i64>, _>("trigger_id")?.map(identifier),
            aims: row.try_get("aims")?,
            kept: row.try_get("kept")?,
            rooms: row.try_get::<Json<Vec<Room>>, _>("rooms")?.0,
        });
    }
    for row in sqlx::query("SELECT * FROM link ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        rows.links.push(Link {
            id: identifier(row.try_get("id")?),
            name: row.try_get("name")?,
            intensity_property_id: identifier(row.try_get("intensity_property_id")?),
            sensitivity_property_id: row
                .try_get::<Option<i64>, _>("sensitivity_property_id")?
                .map(identifier),
            changed_property_id: identifier(row.try_get("changed_property_id")?),
            coefficient: Value::from_thousandths(row.try_get("coefficient")?),
            scope: read(row.try_get("scope")?)?,
            replaces_copy: row.try_get("replaces_copy")?,
            here: row.try_get("here")?,
            place_property_id: row
                .try_get::<Option<i64>, _>("place_property_id")?
                .map(identifier),
            wear: row.try_get::<Option<Json<Wear>>, _>("wear")?.map(|it| it.0),
            response: read(row.try_get("response")?)?,
        });
    }
    for row in sqlx::query("SELECT * FROM trigger ORDER BY id")
        .fetch_all(&mut *connection)
        .await?
    {
        let name: String = row.try_get("name")?;
        let unreadable = |_| StoreError::Unreadable(name.clone());
        let conditions: Json<Vec<Condition>> = row.try_get("conditions")?;
        let chance: i32 = row.try_get("chance")?;
        let cooldown: i64 = row.try_get("cooldown")?;
        rows.triggers.push(Trigger {
            id: identifier(row.try_get("id")?),
            conditions: conditions.0,
            chance: u16::try_from(chance).map_err(unreadable)?,
            cooldown: u64::try_from(cooldown).map_err(unreadable)?,
            name,
        });
    }
    let rules = sqlx::query("SELECT rules FROM world_rules")
        .fetch_optional(&mut *connection)
        .await?;
    if let Some(row) = rules {
        let rules: Json<Rules> = row.try_get("rules")?;
        rows.rules = Some(rules.0);
    }
    Ok(rows)
}
