use super::*;
use crate::catalog::records::Visibility;
use crate::id::RegionId;
use crate::region::entity::TagChange;
use crate::time::GameTime;
use crate::value::Value;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

// A row in every table an act writes, all told by one entity.
fn write(region: &mut Region, of: u64, number: u64) {
    let (entity, other) = (id(of), id(number));
    let at = GameTime::from_seconds(number);
    let value = Value::from_thousandths(i64::try_from(number).expect("small"));
    let own = OwnValue { base: None, value };
    region.values.insert((entity, id(1)), own);
    let part = Part { count: 1, value };
    region.parts.insert((entity, id(1), 0), part);
    region.causes.insert((entity, id(1)), other);
    let tag = OwnTag {
        change: TagChange::Adds,
        visibility: Visibility::Visible,
        cause_id: Some(id(number)),
    };
    region.tags.insert((entity, id(1)), tag);
    let effect = EntityEffect {
        since: at,
        until: None,
        by_id: None,
        packets: Vec::new(),
    };
    region.effects.insert((entity, id(1)), effect);
    let profile = AddedProfile {
        rank: 0,
        since: at,
        until: None,
        degree: 100,
        origin_id: None,
    };
    region.profiles.insert((entity, id(1)), profile);
    let mover = Mover {
        actor_id: id(number),
        at,
        up: true,
    };
    region.movers.insert((entity, id(1)), mover);
    let habit = ActHabit {
        times: number,
        last: at,
    };
    region.act_habits.insert((entity, id(1), id(1)), habit);
}

#[test]
fn puts_back_every_table_an_act_writes() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    // The entity acted on, and a neighbour in the tables which is left alone.
    write(&mut region, 1, 10);
    write(&mut region, 2, 20);
    region.saved = true;
    let before = format!("{region:?}");
    let mut savepoint = Savepoint::new(&region);

    savepoint.keep(&region, id(1));
    write(&mut region, 1, 30);
    // Rows that were not there, on the entity acted on.
    let own = OwnValue {
        base: None,
        value: Value::ZERO,
    };
    region.values.insert((id(1), id(2)), own);
    region.causes.insert((id(1), id(2)), id(30));
    // A later keep does not replace what was found first.
    savepoint.keep(&region, id(1));
    region.created += 1;
    region.saved = false;
    savepoint.restore(&mut region);

    assert_eq!(format!("{region:?}"), before);
}
