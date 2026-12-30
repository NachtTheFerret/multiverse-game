use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Profile, ProfileType};
use crate::id::RegionId;
use crate::photo;
use crate::region::{Access, Way};
use crate::world::World;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn at(seconds: u64) -> GameTime {
    GameTime::from_seconds(seconds)
}

struct Door {
    catalog: Catalog,
    region: Region,
    home: Id<Entity>,
    shop: Id<Entity>,
    // Two who want the same way, one hour long, which lets one in an hour.
    first: Id<Entity>,
    second: Id<Entity>,
}

fn door() -> Door {
    let catalog = Catalog::new(Rows {
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: Default::default(),
        }],
        profiles: vec![Profile {
            rooms: Vec::new(),
            aims: false,
            kept: false,
            id: id(1),
            name: "any".to_owned(),
            type_id: id(1),
            family_id: None,
            parent_id: None,
            values: Default::default(),
            tags: Vec::new(),
            effects: Default::default(),
            trigger_id: None,
        }],
        ..Rows::default()
    })
    .expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let [home, shop, first, second] = [(); 4].map(|()| {
        region
            .create(&catalog, None, id(1), GameTime::START)
            .expect("a known profile")
    });
    for traveller in [first, second] {
        region.set_location(traveller, Some(home)).expect("inside");
    }
    let way = Way {
        seconds: Some(3_600),
        flow: Some(Flow {
            at_once: 1,
            every: 3_600,
        }),
        ..Way::default()
    };
    region.set_way(home, shop, Some(way)).expect("two places");
    Door {
        catalog,
        region,
        home,
        shop,
        first,
        second,
    }
}

impl Door {
    fn send(&mut self, traveller: Id<Entity>) -> Result<GameTime, EntityError> {
        self.region
            .set_out(&self.catalog, traveller, self.shop, GameTime::START)
    }

    fn let_in(&mut self, seconds: u64) {
        self.region
            .let_in(&self.catalog, at(seconds))
            .expect("a sound region");
    }

    fn place(&self, id: Id<Entity>) -> Option<Id<Entity>> {
        self.region.entity(id).expect("known").located_in_id
    }
}

// A line whose one entry of the current time is taken.
fn full_line(now: GameTime) -> Line {
    let mut line = Line::new(now);
    line.used = 1;
    line
}

#[test]
fn keeps_who_waits_at_the_door_until_its_turn() {
    let mut door = door();
    let (first, second) = (door.first, door.second);

    assert_eq!(door.send(first), Ok(at(3_600)));
    assert_eq!(door.send(second), Ok(at(3_600)));
    assert_eq!(door.place(second), Some(door.home));
    door.let_in(3_599);
    assert_eq!(door.place(second), Some(door.home));
    door.let_in(3_600);

    let trip = door.region.trip(second).expect("on its way");
    assert_eq!((trip.departs, trip.arrives), (at(3_600), at(7_200)));
    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn refuses_a_wait_longer_than_accepted() {
    let mut door = door();
    door.region.set_transit(Transit {
        usual_patience: Some(3_599),
        ..Transit::default()
    });
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");

    assert_eq!(door.send(second), Err(EntityError::TooLong(second)));
    assert_eq!(door.place(second), Some(door.home));
    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn stays_at_the_door_of_a_way_shut_while_it_waited() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    let mut way = *door.region.way(door.home, door.shop).expect("there");
    way.access = Some(Access::Closed);
    door.region
        .set_way(door.home, door.shop, Some(way))
        .expect("two places");

    door.let_in(3_600);

    assert_eq!(door.place(second), Some(door.home));
    assert!(door.region.trip(second).is_none());
    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn frees_the_turn_of_who_gives_up() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");

    door.region.give_up(second);
    door.let_in(3_600);

    assert_eq!(door.place(second), Some(door.home));
    assert!(door.region.trip(second).is_none());
}

#[test]
fn keeps_its_place_when_ordered_again_to_the_same_end() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");

    assert_eq!(door.send(second), Ok(at(3_600)));
}

#[test]
fn stays_when_the_way_it_waits_for_is_taken_away() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    door.region
        .set_way(door.home, door.shop, None)
        .expect("two places");

    door.let_in(3_600);

    assert_eq!(door.place(second), Some(door.home));
    assert!(door.region.trip(second).is_none());
    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn joins_again_after_leaving_the_system_while_it_waited() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");

    let load = door
        .region
        .take(&door.catalog, second, door.shop, GameTime::START)
        .expect("leaves");

    assert!(!load.waits_at_a_way(second));
    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn keeps_its_place_when_a_new_order_is_refused() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    let other = door
        .region
        .create(&door.catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    let way = *door.region.way(door.home, door.shop).expect("there");
    door.region
        .set_way(door.home, other, Some(way))
        .expect("two places");
    door.region.set_transit(Transit {
        usual_patience: Some(0),
        ..Transit::default()
    });
    door.region
        .lines
        .insert(both(door.home, other), full_line(GameTime::START));

    let refused = door
        .region
        .set_out(&door.catalog, second, other, GameTime::START);

    assert_eq!(refused, Err(EntityError::TooLong(second)));
    assert!(door.region.waits_at_a_way(second));
}

#[test]
fn still_waits_once_saved_and_loaded() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    let mut world = World::new(1);
    *world.region_mut(RegionId::default()) = door.region;

    let loaded = photo::load(&photo::take(&world)).expect("its own photo");

    let region = loaded.region(RegionId::default()).expect("saved");
    assert!(region.waits_at_a_way(second));
}

#[test]
fn turns_back_from_a_shut_door_when_its_turn_comes() {
    let mut door = door();
    let first = door.first;
    door.send(first).expect("at once");
    door.region
        .set_access(door.shop, Some(Access::Closed))
        .expect("a place");
    door.region
        .arrive_until(&door.catalog, at(3_600), 1)
        .expect("a sound region");
    door.region
        .lines
        .insert(both(door.home, door.shop), full_line(at(3_600)));
    let turn = door
        .region
        .set_out(&door.catalog, first, door.home, at(3_600));
    assert_eq!(turn, Ok(at(7_200)));

    door.let_in(7_200);

    let trip = door.region.trip(first).expect("on its way back");
    assert_eq!((trip.to_id, trip.departs), (door.home, at(7_200)));
}

#[test]
fn takes_the_new_order_without_losing_its_place() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");

    door.region
        .set_out_across(&door.catalog, second, door.shop, GameTime::START)
        .expect("the same place");

    assert!(door.region.queued[&second].cross);
}

#[test]
fn stops_waiting_when_the_ship_it_wanted_to_board_leaves() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    let gate = door
        .region
        .create(&door.catalog, None, id(1), GameTime::START)
        .expect("a known profile");

    door.region
        .take(&door.catalog, door.shop, gate, GameTime::START)
        .expect("leaves");

    assert!(!door.region.waits_at_a_way(second));
}

#[test]
fn keeps_how_long_one_waits_aboard_what_leaves() {
    let mut door = door();
    let transit = Transit {
        usual_patience: Some(5),
        ..Transit::default()
    };
    door.region.set_transit(transit);

    let load = door
        .region
        .take(&door.catalog, door.first, door.shop, GameTime::START)
        .expect("leaves");

    assert_eq!(load.transit, transit);
}

#[test]
fn dates_no_departure_before_the_last_day_it_waited() {
    let mut door = door();
    let (first, second) = (door.first, door.second);
    door.send(first).expect("at once");
    door.send(second).expect("waits");
    let mut way = *door.region.way(door.home, door.shop).expect("there");
    door.let_in(1_000);
    way.flow = Some(Flow {
        at_once: 2,
        every: 3_600,
    });
    door.region
        .set_way(door.home, door.shop, Some(way))
        .expect("two places");

    door.let_in(2_000);

    let trip = door.region.trip(second).expect("on its way");
    assert_eq!(trip.departs, at(1_000));
}
