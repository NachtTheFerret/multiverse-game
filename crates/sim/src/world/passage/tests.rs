use std::collections::BTreeMap;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Gesture, Profile, ProfileTag, ProfileType, Property, PropertyKind, PropertyRule, Tag,
    Visibility,
};
use crate::photo;
use crate::time::SECONDS_PER_DAY;
use crate::value::Value;

const PIETY: u64 = 1;
const PASS: u64 = 1;
const PLAIN: u64 = 1;
const TOWN: u64 = 2;
const BEARER: u64 = 3;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn profile(counter: u64, piety: Option<i64>, tag: Option<u64>) -> Profile {
    let rule = PropertyRule {
        base: piety.map(points),
        ..PropertyRule::default()
    };
    Profile {
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: (counter != PLAIN).then(|| id(PLAIN)),
        values: BTreeMap::from([(id(PIETY), rule)]),
        effects: Default::default(),
        trigger_id: None,
        aims: false,
        kept: false,
        tags: tag
            .iter()
            .map(|&tag| ProfileTag {
                tag_id: id(tag),
                gesture: Gesture::Gives,
                visibility: Visibility::Visible,
            })
            .collect(),
    }
}

fn catalog() -> Catalog {
    Catalog::new(Rows {
        properties: vec![Property {
            id: id(PIETY),
            name: "piety".to_owned(),
            kind: PropertyKind::Bar,
            carried_by: Carrier::Mind,
            default_min: points(-100),
            default_max: points(100),
            default_speed: points(4),
            reference: points(10),
            pacing: Default::default(),
            splits_groups: false,
        }],
        tags: vec![Tag {
            id: id(PASS),
            name: "pass".to_owned(),
        }],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: [id(PIETY)].into(),
        }],
        profiles: vec![
            profile(PLAIN, None, None),
            profile(TOWN, Some(40), None),
            profile(BEARER, None, Some(PASS)),
        ],
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

// Two systems, a dock in each, a passage of two days between them and a ship at the first.
struct Two {
    world: World,
    catalog: Catalog,
    here: Gate,
    there: Gate,
    ship: Id<Entity>,
}

fn born(world: &mut World, catalog: &Catalog, region: RegionId, profile: u64) -> Id<Entity> {
    let now = world.now();
    world
        .region_mut(region)
        .create(catalog, None, id(profile), now)
        .expect("a known profile")
}

fn two() -> Two {
    let (mut world, catalog) = (World::new(1), catalog());
    let far = RegionId::new(1).expect("a small region");
    let [here, there] = [RegionId::default(), far].map(|region| Gate {
        region,
        place: born(&mut world, &catalog, region, PLAIN),
    });
    let ship = born(&mut world, &catalog, here.region, PLAIN);
    inside(&mut world, ship, here.place);
    let passage = Passage {
        seconds: 2 * SECONDS_PER_DAY,
        access: None,
    };
    world
        .set_passage(here, there, Some(passage))
        .expect("two systems");
    Two {
        world,
        catalog,
        here,
        there,
        ship,
    }
}

fn inside(world: &mut World, entity: Id<Entity>, place: Id<Entity>) {
    world
        .region_mut(RegionId::default())
        .set_location(entity, Some(place))
        .expect("no loop");
}

impl Two {
    fn send(&mut self) -> Result<GameTime, EntityError> {
        self.world
            .send(&self.catalog, self.here.region, self.ship, self.there)
    }

    fn days(&mut self, days: u32) {
        for _ in 0..days {
            self.world.pass_day(&self.catalog).expect("a sound world");
        }
    }

    // In how many systems an entity is.
    fn systems(&self, entity: Id<Entity>) -> usize {
        let holds = |region: &&Region| region.entity(entity).is_ok();
        self.world.regions().filter(holds).count()
    }

    fn piety(&self, region: RegionId, entity: Id<Entity>) -> Value {
        let region = self.world.region(region).expect("a system");
        let found = region.resolve(&self.catalog, entity, id(PIETY));
        found.expect("a known entity").value
    }
}

#[test]
fn takes_all_aboard_and_is_never_in_two_systems() {
    let mut two = two();
    let sailor = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, sailor, two.ship);

    two.send().expect("an open passage");

    assert_eq!(two.systems(two.ship) + two.systems(sailor), 0);
    let load = two.world.voyage(two.ship).expect("under way").load();
    assert!(load.entity(sailor).is_ok());
    two.days(2);
    assert_eq!((two.systems(two.ship), two.systems(sailor)), (1, 1));
    let there = two.world.region(two.there.region).expect("a system");
    let at = |id| there.entity(id).expect("arrived").located_in_id;
    assert_eq!(at(two.ship), Some(two.there.place));
    assert_eq!(at(sailor), Some(two.ship));
    assert!(two.world.voyage(two.ship).is_none());
}

#[test]
fn keeps_what_the_home_left_behind_gave() {
    let mut two = two();
    let town = born(&mut two.world, &two.catalog, two.here.region, TOWN);
    let region = two.world.region_mut(two.here.region);
    region.set_home(two.ship, Some(town)).expect("no loop");

    two.send().expect("an open passage");
    two.days(3);

    assert_eq!(two.piety(two.there.region, two.ship), points(40));
}

#[test]
fn sends_what_flies_to_a_ship_that_left_to_the_gate() {
    let mut two = two();
    let moon = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let visitor = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, visitor, moon);
    let now = two.world.now();
    let region = two.world.region_mut(two.here.region);
    let way = crate::region::Way {
        seconds: Some(SECONDS_PER_DAY),
        ..Default::default()
    };
    region
        .set_way(moon, two.ship, Some(way))
        .expect("two places");
    region
        .set_out(&two.catalog, visitor, two.ship, now)
        .expect("a way of its own time");

    two.send().expect("an open passage");
    two.days(2);

    let region = two.world.region(two.here.region).expect("a system");
    let visitor = region.entity(visitor).expect("stayed");
    assert_eq!(visitor.located_in_id, Some(two.here.place));
}

#[test]
fn waits_at_a_shut_door_and_goes_back_the_way_it_came() {
    let mut two = two();
    two.send().expect("an open passage");
    let region = two.world.region_mut(two.there.region);
    region
        .set_access(two.there.place, Some(Access::Reserved(id(PASS))))
        .expect("a place");

    two.days(3);
    assert!(two.world.voyage(two.ship).is_some());
    two.world.turn_back(two.ship).expect("held at the door");
    two.days(2);

    let region = two.world.region(two.here.region).expect("a system");
    let ship = region.entity(two.ship).expect("back");
    assert_eq!(ship.located_in_id, Some(two.here.place));
}

#[test]
fn lets_who_has_the_tag_through_a_reserved_passage() {
    let mut two = two();
    let reserved = Passage {
        seconds: SECONDS_PER_DAY,
        access: Some(Access::Reserved(id(PASS))),
    };
    let set = two.world.set_passage(two.here, two.there, Some(reserved));
    set.expect("two systems");
    assert_eq!(two.send(), Err(EntityError::Shut(two.there.place)));

    two.ship = born(&mut two.world, &two.catalog, two.here.region, BEARER);
    inside(&mut two.world, two.ship, two.here.place);
    two.send().expect("it has the tag");
    two.days(1);

    assert_eq!(two.systems(two.ship), 1);
}

#[test]
fn refuses_to_leave_without_a_passage_or_from_a_closed_place() {
    let mut two = two();
    let region = two.world.region_mut(two.here.region);
    region
        .set_access(two.here.place, Some(Access::Closed))
        .expect("a place");
    assert_eq!(two.send(), Err(EntityError::Shut(two.here.place)));

    two.world
        .set_passage(two.here, two.there, None)
        .expect("two systems");

    assert_eq!(two.send(), Err(EntityError::NoWay(two.there.place)));
    assert_eq!(two.systems(two.ship), 1);
}

#[test]
fn is_saved_and_read_back_between_two_systems() {
    let mut two = two();
    two.send().expect("an open passage");
    two.days(1);

    let photos = photo::Photos {
        core: photo::take_core(&two.world),
        regions: two
            .world
            .regions()
            .map(|region| (region.id(), photo::take_region(region)))
            .collect(),
    };
    two.world = photo::load(&photos).expect("a sound photo");
    two.days(1);

    assert_eq!(two.systems(two.ship), 1);
}
