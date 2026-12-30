use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Profile, ProfileType};
use crate::id::RegionId;
use crate::region::{Access, Way};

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
