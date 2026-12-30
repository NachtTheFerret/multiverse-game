use std::collections::BTreeMap;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Effect, Gesture, Mode, Modifier, Profile, ProfileTag, ProfileType, Property,
    PropertyKind, PropertyRule, Rules, Tag, TagMode, Visibility,
};
use crate::photo;
use crate::region::{Orbit, Position};
use crate::time::SECONDS_PER_DAY;
use crate::value::Value;
use crate::world::{Accepted, End, Flow, Hazard, LIGHT_YEAR, Means, Schedule, Sizes, Transit};

const PIETY: u64 = 1;
const PASS: u64 = 1;
const PLAIN: u64 = 1;
const TOWN: u64 = 2;
const BEARER: u64 = 3;
// What can reach ten light-years and take two others.
const JUMPER: u64 = 4;
const RANGE: u64 = 2;
const LOAD: u64 = 3;
const FAST: u64 = 5;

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
        rooms: Vec::new(),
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

fn number(counter: u64) -> Property {
    Property {
        id: id(counter),
        name: format!("number {counter}"),
        kind: PropertyKind::Number,
        carried_by: Carrier::Body,
        default_min: Value::ZERO,
        default_max: points(1_000),
        default_speed: points(1),
        reference: points(1),
        pacing: Default::default(),
        splits_groups: false,
    }
}

fn jumper() -> Profile {
    let mut jumper = profile(JUMPER, None, None);
    for (property, value) in [(RANGE, 10), (LOAD, 2), (FAST, 100)] {
        let rule = PropertyRule {
            base: Some(points(value)),
            ..PropertyRule::default()
        };
        jumper.values.insert(id(property), rule);
    }
    jumper
}

// The speed is the range number: a jumper does ten kilometres an hour.
fn rules() -> Rules {
    Rules {
        bar: Rules::default_bar(),
        speed_property_id: Some(id(RANGE)),
        handling: Default::default(),
        place_tag_id: None,
        docking: None,
        trip_acts: Default::default(),
        protection: Default::default(),
        ways: None,
        modes: Vec::new(),
        accepted_risk: 5,
        risk_property_id: None,
        days_per_year: 364,
        levels: vec![points(16), points(46), points(71), points(89)],
        resistance: points(125),
        reactions: vec![0; 9],
        max_intensity: 4,
        max_sensitivity: 4,
        turn_keeps: 70,
        slowest: 5,
        calm_days: 60,
        revive: 17,
        most_lasting: 300,
        days_ratio: [25, 400],
        risk_ratio: [25, 400],
        author_days: 90,
        fact_years: 10,
        tally_days: 30,
        most_strikes: 24,
        effect_packets: 10,
        sorting_days: 30,
        split_share: 25,
        split_segment: 1,
        groups_per_place: 20,
        merge_gap: 10,
        crowd_curve: Rules::default_crowd_curve(),
        crowd_habit_property_id: None,
        arrived: 1,
        speed_ratio: [25, 400],
        day_factors: Rules::default_day_factors(),
    }
}

fn catalog() -> Catalog {
    catalog_with(rules())
}

fn catalog_with(rules: Rules) -> Catalog {
    Catalog::new(Rows {
        properties: vec![
            number(RANGE),
            number(LOAD),
            number(FAST),
            Property {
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
            },
        ],
        effects: vec![
            Effect {
                id: id(1),
                name: "shaken".to_owned(),
                exclusive_family: None,
                strength: 0,
                duration: None,
                tag_mode: TagMode::All,
                tags: Default::default(),
                modifiers: vec![Modifier::Add {
                    property: id(PIETY),
                    amount: points(10),
                }],
                actions: Vec::new(),
                reach: Default::default(),
            },
            Effect {
                id: id(2),
                name: "lulled".to_owned(),
                exclusive_family: None,
                strength: 0,
                duration: Some(SECONDS_PER_DAY),
                tag_mode: TagMode::All,
                tags: Default::default(),
                modifiers: Vec::new(),
                actions: Vec::new(),
                reach: Default::default(),
            },
        ],
        rules: Some(rules),
        tags: vec![Tag {
            id: id(PASS),
            name: "pass".to_owned(),
        }],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: [id(PIETY), id(RANGE), id(LOAD), id(FAST)].into(),
        }],
        profiles: vec![
            profile(PLAIN, None, None),
            profile(TOWN, Some(40), None),
            profile(BEARER, None, Some(PASS)),
            jumper(),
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
        open: None,
        hazard: None,
        ..Passage::default()
    };
    world
        .set_passage(here, there, Some(passage.clone()))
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
    two.world
        .turn_back(&two.catalog, two.ship)
        .expect("held at the door");
    two.days(2);

    let region = two.world.region(two.here.region).expect("a system");
    let ship = region.entity(two.ship).expect("back");
    assert_eq!(ship.located_in_id, Some(two.here.place));
}

// The ship held at the far door, and the gate it left by gone to a third system, as a
// vehicle does.
fn stranded(profile: u64) -> Two {
    let mut two = two();
    let third = RegionId::new(2).expect("a small region");
    let far = Gate {
        region: third,
        place: born(&mut two.world, &two.catalog, third, PLAIN),
    };
    let outer = two.here;
    let gate = born(&mut two.world, &two.catalog, outer.region, PLAIN);
    inside(&mut two.world, gate, outer.place);
    two.ship = born(&mut two.world, &two.catalog, outer.region, profile);
    inside(&mut two.world, two.ship, gate);
    let passage = Passage {
        seconds: SECONDS_PER_DAY,
        ..Passage::default()
    };
    two.here = Gate {
        place: gate,
        ..outer
    };
    for (one, other) in [(two.here, two.there), (outer, far)] {
        let set = two.world.set_passage(one, other, Some(passage.clone()));
        set.expect("two systems");
    }
    two.send().expect("an open passage");
    let region = two.world.region_mut(two.there.region);
    region
        .set_access(two.there.place, Some(Access::Closed))
        .expect("a place");
    two.world
        .send(&two.catalog, outer.region, gate, far)
        .expect("the gate leaves");
    two.days(3);
    two.here = outer;
    two
}

#[test]
fn goes_to_another_gate_of_its_system_when_the_one_it_left_has_gone() {
    // The place the gate was in still has a passage of its own.
    let mut two = stranded(PLAIN);

    two.world
        .turn_back(&two.catalog, two.ship)
        .expect("another gate");
    two.days(2);

    let region = two.world.region(two.here.region).expect("a system");
    let ship = region.entity(two.ship).expect("back");
    assert_eq!(ship.located_in_id, Some(two.here.place));
}

// The same, with no passage left in its system, and the systems a thousand kilometres apart.
fn cut_off(profile: u64) -> Two {
    let mut two = stranded(profile);
    let third = RegionId::new(2).expect("a small region");
    let region = two.world.region(third).expect("a system");
    let others: Vec<_> = region.entities().map(|entity| entity.id).collect();
    let others = others.into_iter().map(|place| Gate {
        region: third,
        place,
    });
    for other in others.chain([two.there]) {
        let taken = two.world.set_passage(two.here, other, None);
        taken.expect("taken away");
    }
    two.world.set_star(two.here.region, Position::default());
    two.world
        .set_star(two.there.region, Position { x: 1_000_000, y: 0 });
    two
}

#[test]
fn crosses_the_void_back_when_its_system_has_no_gate_left() {
    let mut two = cut_off(JUMPER);

    two.world
        .turn_back(&two.catalog, two.ship)
        .expect("through the void");
    let voyage = two.world.voyage(two.ship).expect("in the void");
    assert!(voyage.adrift.is_some());
    // A hundred hours at ten kilometres an hour.
    two.days(5);

    let region = two.world.region(two.here.region).expect("a system");
    let ship = region.entity(two.ship).expect("back");
    assert!(ship.located_in_id.is_some());
}

#[test]
fn lands_from_the_void_on_a_place_not_on_what_lies_there() {
    let mut two = cut_off(JUMPER);
    let region = two.here.region;
    let town = born(&mut two.world, &two.catalog, region, BEARER);
    two.catalog = catalog_with(Rules {
        place_tag_id: Some(id(PASS)),
        ..rules()
    });

    two.world
        .turn_back(&two.catalog, two.ship)
        .expect("through the void");
    let voyage = two.world.voyage(two.ship).expect("in the void");

    assert_eq!(voyage.to.place, town);
}

#[test]
fn passes_over_a_gate_whose_passage_would_refuse_it() {
    let mut two = stranded(PLAIN);
    let region = two.here.region;
    let gate = Gate {
        region,
        place: born(&mut two.world, &two.catalog, region, PLAIN),
    };
    let shut = Passage {
        access: Some(Access::Closed),
        ..Passage::default()
    };
    // The place the gate was in comes first, but its passage from here is closed.
    for (one, passage) in [(two.here, shut), (gate, Passage::default())] {
        let set = two.world.set_passage(one, two.there, Some(passage));
        set.expect("two systems");
    }

    two.world
        .turn_back(&two.catalog, two.ship)
        .expect("another gate");
    let voyage = two.world.voyage(two.ship).expect("on the way");

    assert_eq!(voyage.to, gate);
}

#[test]
fn stays_at_the_door_when_there_is_no_gate_left_and_it_cannot_move() {
    let mut two = cut_off(PLAIN);

    let back = two.world.turn_back(&two.catalog, two.ship);

    assert_eq!(back, Err(EntityError::CannotTravel(two.ship)));
}

#[test]
fn lets_who_has_the_tag_through_a_reserved_passage() {
    let mut two = two();
    let reserved = Passage {
        seconds: SECONDS_PER_DAY,
        access: Some(Access::Reserved(id(PASS))),
        open: None,
        hazard: None,
        ..Passage::default()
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

#[test]
fn takes_what_turns_around_it_and_leaves_no_one_counted_from_the_other_side() {
    let mut two = two();
    let moon = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let probe = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let parcel = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, probe, moon);
    inside(&mut two.world, parcel, two.ship);
    let ship = two.ship;
    let region = two.world.region_mut(two.here.region);
    for (body, centre) in [(probe, ship), (parcel, moon)] {
        let around = Orbit {
            centre_id: centre,
            radius: 10,
            period: 60,
            phase: 0,
        };
        region.set_orbit(body, Some(around)).expect("no loop");
    }

    two.send().expect("an open passage");

    let load = two.world.voyage(ship).expect("under way").load();
    let probe = load.entity(probe).expect("it turns around the ship");
    assert_eq!(probe.located_in_id, None);
    assert!(load.orbit(parcel).is_none(), "it keeps only the ship");
    two.days(2);
}

#[test]
fn refuses_to_leave_when_its_gate_would_be_counted_from_itself() {
    let mut two = two();
    let visitor = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let moon = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, visitor, moon);
    let (ship, gate, now) = (two.ship, two.here.place, two.world.now());
    let region = two.world.region_mut(two.here.region);
    let around = Orbit {
        centre_id: visitor,
        radius: 10,
        period: 60,
        phase: 0,
    };
    region.set_orbit(gate, Some(around)).expect("no loop");
    let way = crate::region::Way {
        seconds: Some(SECONDS_PER_DAY),
        ..Default::default()
    };
    region.set_way(moon, ship, Some(way)).expect("two places");
    // The ship turns elsewhere while at the gate, so the visitor may be sent to it.
    let elsewhere = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let region = two.world.region_mut(two.here.region);
    let apart = Orbit {
        centre_id: elsewhere,
        ..around
    };
    region.set_orbit(ship, Some(apart)).expect("no loop");

    region
        .set_out(&two.catalog, visitor, ship, now)
        .expect("a way of its own time");

    assert_eq!(two.send(), Err(EntityError::InsideItself(gate)));
}

#[test]
fn keeps_waiting_when_its_gate_has_left_and_the_world_goes_on() {
    let mut two = two();
    let third = RegionId::new(2).expect("a small region");
    let far = Gate {
        region: third,
        place: born(&mut two.world, &two.catalog, third, PLAIN),
    };
    let gate = born(&mut two.world, &two.catalog, two.there.region, PLAIN);
    let region = two.world.region_mut(two.there.region);
    region
        .set_location(gate, Some(two.there.place))
        .expect("no loop");
    let passage = Passage {
        seconds: SECONDS_PER_DAY,
        access: None,
        open: None,
        hazard: None,
        ..Passage::default()
    };
    let inner = Gate {
        place: gate,
        ..two.there
    };
    two.world
        .set_passage(two.here, inner, Some(passage.clone()))
        .expect("two systems");
    two.world
        .set_passage(two.there, far, Some(passage.clone()))
        .expect("two systems");
    two.there = inner;
    two.send().expect("an open passage");
    two.world
        .send(&two.catalog, inner.region, gate, far)
        .expect("the gate leaves");

    two.days(3);

    assert!(two.world.voyage(two.ship).is_some());
}

#[test]
fn forgets_the_remembered_value_with_a_new_home() {
    let mut two = two();
    let town = born(&mut two.world, &two.catalog, two.here.region, TOWN);
    let region = two.world.region_mut(two.here.region);
    region.set_home(two.ship, Some(town)).expect("no loop");
    two.send().expect("an open passage");
    two.days(2);

    let region = two.world.region_mut(two.there.region);
    let plain = two.there.place;
    region.set_home(two.ship, Some(plain)).expect("no loop");

    assert_eq!(two.piety(two.there.region, two.ship), Value::ZERO);
}

#[test]
fn takes_along_what_is_written_of_those_aboard() {
    let mut two = two();
    let ship = two.ship;
    let region = two.world.region_mut(two.here.region);
    region.make_group(ship, 10).expect("a group");
    region
        .set_access(ship, Some(Access::Reserved(id(PASS))))
        .expect("a place");

    two.send().expect("an open passage");
    two.days(2);

    let region = two.world.region(two.there.region).expect("a system");
    assert_eq!(region.group(ship).expect("still a group").headcount, 10);
    let here = two.world.region(two.here.region).expect("a system");
    assert!(here.group(ship).is_none());
}

#[test]
fn refuses_a_crossing_that_takes_for_ever_and_a_group_as_a_gate() {
    let mut two = two();
    let endless = Passage {
        seconds: u64::MAX,
        access: None,
        open: None,
        hazard: None,
        ..Passage::default()
    };
    let refused = two.world.set_passage(two.here, two.there, Some(endless));
    assert_eq!(refused, Err(EntityError::NoWay(two.there.place)));

    let region = two.world.region_mut(two.there.region);
    region.make_group(two.there.place, 3).expect("a group");
    let open = Passage {
        seconds: 1,
        access: None,
        open: None,
        hazard: None,
        ..Passage::default()
    };
    let refused = two.world.set_passage(two.here, two.there, Some(open));
    assert_eq!(refused, Err(EntityError::NoWay(two.there.place)));
    two.world
        .set_passage(two.here, two.there, None)
        .expect("taken away all the same");
}

// Someone aboard the ship walking to a cabin of it, for a day.
fn walker(two: &mut Two) -> (Id<Entity>, Id<Entity>) {
    let [cabin, deck, walker] =
        [(); 3].map(|()| born(&mut two.world, &two.catalog, two.here.region, PLAIN));
    inside(&mut two.world, cabin, two.ship);
    inside(&mut two.world, deck, two.ship);
    inside(&mut two.world, walker, deck);
    let now = two.world.now();
    let region = two.world.region_mut(two.here.region);
    let way = crate::region::Way {
        seconds: Some(SECONDS_PER_DAY),
        ..Default::default()
    };
    region.set_way(deck, cabin, Some(way)).expect("two places");
    region
        .set_out(&two.catalog, walker, cabin, now)
        .expect("a way of its own time");
    (walker, cabin)
}

#[test]
fn ends_a_walk_aboard_when_the_ship_leaves() {
    let mut two = two();
    let (walker, cabin) = walker(&mut two);

    two.send().expect("an open passage");

    let load = two.world.voyage(two.ship).expect("under way").load();
    assert!(load.trip(walker).is_none());
    assert_eq!(
        load.entity(walker).expect("aboard").located_in_id,
        Some(cabin)
    );
}

#[test]
fn leaves_a_walker_outside_a_cabin_reserved_on_the_way() {
    let mut two = two();
    let (walker, cabin) = walker(&mut two);
    let region = two.world.region_mut(two.here.region);
    let deck = region.entity(walker).expect("born").located_in_id;
    assert_eq!(deck, None, "on the way");
    region
        .set_access(cabin, Some(Access::Reserved(id(PASS))))
        .expect("a place");

    two.send().expect("an open passage");

    let load = two.world.voyage(two.ship).expect("under way").load();
    let found = load.entity(walker).expect("aboard").located_in_id;
    assert!(found.is_some_and(|place| place != cabin));
}

#[test]
fn waits_when_the_passage_shuts_during_the_crossing() {
    let mut two = two();
    two.send().expect("an open passage");
    let shut = Passage {
        seconds: SECONDS_PER_DAY,
        access: Some(Access::Closed),
        open: None,
        hazard: None,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(shut))
        .expect("two systems");

    two.days(3);

    assert!(two.world.voyage(two.ship).is_some());
}

#[test]
fn makes_a_group_of_its_own_of_a_part_that_leaves_alone() {
    let mut two = two();
    let army = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let ship = two.ship;
    let region = two.world.region_mut(two.here.region);
    region.make_group(army, 10).expect("a group");
    region.make_group(ship, 5).expect("a group");
    region
        .set_parent_group(ship, Some(army))
        .expect("two groups");

    two.send().expect("an open passage");

    let load = two.world.voyage(ship).expect("under way").load();
    assert_eq!(load.group(ship).expect("a group").parent_id, None);
}

#[test]
fn opens_a_loop_of_homes_made_while_apart() {
    let mut two = two();
    let town = born(&mut two.world, &two.catalog, two.here.region, TOWN);
    let child = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    let ship = two.ship;
    let region = two.world.region_mut(two.here.region);
    region.set_home(ship, Some(town)).expect("no loop");
    region.set_home(child, Some(ship)).expect("no loop");
    two.send().expect("an open passage");
    two.days(2);
    let region = two.world.region_mut(two.here.region);
    region
        .set_home(town, Some(child))
        .expect("the ship is away");

    two.world
        .send(&two.catalog, two.there.region, ship, two.here)
        .expect("the way back");
    two.days(2);

    // Read without going round for ever.
    let region = two.world.region(two.here.region).expect("a system");
    assert_eq!(region.entity(ship).expect("back").lives_in_id, None);
    two.piety(two.here.region, child);
}

// A teleportation: within range, a few others at most, in a second.
fn teleport(two: &mut Two, light_years: u64) -> Id<Entity> {
    let far = i64::try_from(light_years * LIGHT_YEAR).expect("near enough");
    two.world.set_star(two.here.region, Position::default());
    two.world
        .set_star(two.there.region, Position { x: far, y: 0 });
    let means = Means {
        range: Some(id(RANGE)),
        load: Some(id(LOAD)),
        seconds: Some(1),
        through: Some(id(PASS)),
    };
    two.world.set_means("teleport", Some(means));
    let jumper = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, jumper, two.here.place);
    jumper
}

fn jump(two: &mut Two, traveller: Id<Entity>) -> Result<GameTime, EntityError> {
    let (region, to) = (two.here.region, two.there);
    two.world
        .cross(&two.catalog, region, traveller, "teleport", to)
}

#[test]
fn crosses_without_a_passage_by_a_means_within_its_range() {
    let mut two = two();
    let jumper = teleport(&mut two, 9);

    jump(&mut two, jumper).expect("within range");
    two.days(1);

    let there = two.world.region(two.there.region).expect("a system");
    let found = there.entity(jumper).expect("arrived").located_in_id;
    assert_eq!(found, Some(two.there.place));
}

#[test]
fn refuses_what_is_out_of_reach_too_loaded_or_without_the_means() {
    let mut two = two();
    let jumper = teleport(&mut two, 11);
    assert_eq!(jump(&mut two, jumper), Err(EntityError::TooFar(jumper)));

    let jumper = teleport(&mut two, 9);
    for _ in 0..3 {
        let aboard = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
        inside(&mut two.world, aboard, jumper);
    }
    assert_eq!(jump(&mut two, jumper), Err(EntityError::TooMany(jumper)));

    let ship = two.ship;
    assert_eq!(jump(&mut two, ship), Err(EntityError::TooFar(ship)));
    two.world.set_means("teleport", None);
    let gone = Err(EntityError::NoWay(two.there.place));
    assert_eq!(jump(&mut two, jumper), gone);
}

#[test]
fn takes_the_time_of_the_distance_through_the_void() {
    let mut two = two();
    let jumper = teleport(&mut two, 1);
    two.world.set_means("void", Some(Means::default()));
    let (region, to) = (two.here.region, two.there);
    let ship = two.ship;

    two.world
        .set_star(two.there.region, Position { x: 36_000, y: 0 });
    let none = two.world.cross(&two.catalog, region, ship, "void", to);
    assert_eq!(none, Err(EntityError::CannotTravel(ship)), "no speed");
    let slow = two
        .world
        .cross(&two.catalog, region, jumper, "void", to)
        .expect("it has a speed");

    // Thirty-six kilometres at ten an hour.
    assert_eq!(slow.seconds(), 12_960);
}

#[test]
fn a_passage_shut_between_the_same_places_does_not_hold_a_teleportation() {
    let mut two = two();
    let jumper = teleport(&mut two, 9);
    jump(&mut two, jumper).expect("within range");
    let shut = Passage {
        seconds: 1,
        access: Some(Access::Closed),
        open: None,
        hazard: None,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(shut))
        .expect("two systems");

    two.days(1);

    assert!(two.world.voyage(jumper).is_none());
}

#[test]
fn comes_and_goes_by_its_schedule() {
    let mut two = two();
    // Who accepts no wait is not put in line for the passage to come back.
    two.world.set_transit(Transit {
        usual_patience: Some(0),
        ..Transit::default()
    });
    let an_hour_a_day = Passage {
        seconds: 1,
        access: None,
        open: Some(Schedule {
            starts: GameTime::from_seconds(0),
            lasts: Some(3_600),
            every: Some(SECONDS_PER_DAY),
        }),
        hazard: None,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(an_hour_a_day))
        .expect("two systems");

    two.world.run_until(GameTime::from_seconds(7_200));
    assert_eq!(two.send(), Err(EntityError::TooLong(two.ship)));
    two.world.run_until(GameTime::from_seconds(SECONDS_PER_DAY));

    two.send().expect("it is back");
}

#[test]
fn refuses_to_leave_from_a_group() {
    let mut two = two();
    let region = two.world.region_mut(two.here.region);
    region.make_group(two.here.place, 3).expect("a group");

    assert_eq!(two.send(), Err(EntityError::NoWay(two.here.place)));
}

#[test]
fn keeps_the_risk_the_passage_had_and_ignores_an_unknown_effect() {
    for (effect, felt) in [(1, 10), (99, 0)] {
        let mut two = two();
        let risky = Passage {
            seconds: 1,
            access: None,
            open: None,
            hazard: Some(Hazard {
                chance: 100,
                effect_id: id(effect),
            }),
            ..Passage::default()
        };
        two.world
            .set_passage(two.here, two.there, Some(risky))
            .expect("two systems");
        two.send().expect("an open passage");
        two.world
            .set_passage(two.here, two.there, None)
            .expect("taken away");

        two.days(1);

        assert_eq!(two.piety(two.there.region, two.ship), points(felt));
    }
}

#[test]
fn a_closed_place_stops_a_teleportation_unless_it_passes_through() {
    let mut two = two();
    let jumper = teleport(&mut two, 9);
    let region = two.world.region_mut(two.here.region);
    region
        .set_access(two.here.place, Some(Access::Closed))
        .expect("a place");
    assert_eq!(
        jump(&mut two, jumper),
        Err(EntityError::Shut(two.here.place))
    );

    let bearer = born(&mut two.world, &two.catalog, two.here.region, BEARER);
    inside(&mut two.world, bearer, two.here.place);
    two.world.set_means(
        "ghost",
        Some(Means {
            seconds: Some(1),
            through: Some(id(PASS)),
            ..Means::default()
        }),
    );
    let region = two.world.region_mut(two.there.region);
    region
        .set_access(two.there.place, Some(Access::Closed))
        .expect("a place");
    let (from, to) = (two.here.region, two.there);
    two.world
        .cross(&two.catalog, from, bearer, "ghost", to)
        .expect("it passes through");
    two.days(1);

    assert_eq!(two.systems(bearer), 1);
    assert!(two.world.voyage(bearer).is_none());
}

#[test]
fn is_shut_when_a_passage_that_comes_and_goes_is_not_there() {
    let mut two = two();
    // Who accepts no wait is not put in line for the passage to come back.
    two.world.set_transit(Transit {
        usual_patience: Some(0),
        ..Transit::default()
    });
    let later = Passage {
        seconds: 1,
        access: None,
        open: Some(Schedule {
            starts: GameTime::from_seconds(SECONDS_PER_DAY),
            lasts: None,
            every: None,
        }),
        hazard: None,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(later))
        .expect("two systems");
    assert_eq!(two.send(), Err(EntityError::TooLong(two.ship)));

    two.days(1);

    two.send().expect("it is there now");
}

#[test]
fn may_harm_all_aboard_on_a_hazardous_passage() {
    for (chance, felt) in [(100, 10), (0, 0)] {
        let mut two = two();
        let sailor = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
        inside(&mut two.world, sailor, two.ship);
        let passage = Passage {
            seconds: 1,
            access: None,
            open: None,
            hazard: Some(Hazard {
                chance,
                effect_id: id(1),
            }),
            ..Passage::default()
        };
        two.world
            .set_passage(two.here, two.there, Some(passage.clone()))
            .expect("two systems");

        two.send().expect("an open passage");
        two.days(1);

        assert_eq!(two.piety(two.there.region, sailor), points(felt));
    }
}

const HOUR: u64 = 3_600;

// A passage of a second that lets one in every hour.
fn narrow(two: &mut Two) -> Passage {
    let passage = Passage {
        seconds: 1,
        flow: Some(Flow {
            at_once: 1,
            every: HOUR,
        }),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    passage
}

// Ships at the first dock, the fixture's first.
fn ships(two: &mut Two, others: usize) -> Vec<Id<Entity>> {
    let mut ships = vec![two.ship];
    for _ in 0..others {
        let ship = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
        inside(&mut two.world, ship, two.here.place);
        ships.push(ship);
    }
    ships
}

fn send(two: &mut Two, ship: Id<Entity>) -> Result<u64, EntityError> {
    let (region, to) = (two.here.region, two.there);
    let sent = two.world.send(&two.catalog, region, ship, to);
    sent.map(GameTime::seconds)
}

fn line(two: &Two) -> Vec<Id<Entity>> {
    two.world.waiting(two.here, two.there).collect()
}

#[test]
fn lets_in_so_many_at_a_time_the_first_come_first_and_counts_the_wait() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 2);

    let due: Vec<_> = ships.iter().map(|&ship| send(&mut two, ship)).collect();

    assert_eq!(due, [Ok(1), Ok(HOUR + 1), Ok(2 * HOUR + 1)]);
    assert_eq!(line(&two), ships[1..]);
    assert_eq!(send(&mut two, ships[2]), Ok(2 * HOUR + 1), "its place");
    two.days(1);
    assert!(line(&two).is_empty());
    let left = |ship| two.world.voyage(ship).map(|v| v.departs.seconds());
    assert_eq!(left(ships[2]), None, "arrived");
    assert!(ships.iter().all(|&ship| two.systems(ship) == 1));
}

#[test]
fn does_not_line_up_to_wait_longer_than_it_accepts() {
    let mut two = two();
    narrow(&mut two);
    two.world.set_transit(Transit {
        usual_patience: Some(HOUR),
        ..Transit::default()
    });
    let ships = ships(&mut two, 2);

    send(&mut two, ships[0]).expect("free");
    send(&mut two, ships[1]).expect("an hour");

    let third = send(&mut two, ships[2]);
    assert_eq!(third, Err(EntityError::TooLong(ships[2])));
    two.world.set_transit(Transit {
        patience: Some(id(RANGE)),
        ..Transit::default()
    });
    let jumper = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, jumper, two.here.place);
    send(&mut two, jumper).expect("it accepts ten hours");
}

#[test]
fn waits_the_usual_time_when_its_patience_was_never_written() {
    let mut two = two();
    narrow(&mut two);
    two.world.set_transit(Transit {
        patience: Some(id(RANGE)),
        usual_patience: Some(HOUR),
        ..Transit::default()
    });
    let ships = ships(&mut two, 1);

    send(&mut two, ships[0]).expect("free");

    assert_eq!(send(&mut two, ships[1]), Ok(HOUR + 1), "an hour");
}

#[test]
fn never_waits_when_its_patience_was_written_as_zero() {
    let mut two = two();
    narrow(&mut two);
    two.world.set_transit(Transit {
        patience: Some(id(RANGE)),
        usual_patience: Some(HOUR),
        ..Transit::default()
    });
    let ships = ships(&mut two, 1);
    let (catalog, here) = (&two.catalog, two.here.region);
    let region = two.world.region_mut(here);
    region
        .set_own_base(catalog, ships[1], id(RANGE), Value::ZERO)
        .expect("its own property");

    send(&mut two, ships[0]).expect("free");

    assert_eq!(
        send(&mut two, ships[1]),
        Err(EntityError::TooLong(ships[1]))
    );
}

#[test]
fn takes_only_the_sizes_it_is_made_for() {
    let mut two = two();
    two.world.set_transit(Transit {
        size: Some(id(LOAD)),
        ..Transit::default()
    });
    let jumper = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, jumper, two.here.place);
    let ship = two.ship;
    for (smallest, largest, refused) in [(Some(1), None, ship), (None, Some(1), jumper)] {
        let passage = Passage {
            seconds: 1,
            sizes: Sizes {
                smallest: smallest.map(points),
                largest: largest.map(points),
            },
            ..Passage::default()
        };
        two.world
            .set_passage(two.here, two.there, Some(passage.clone()))
            .expect("two systems");

        assert_eq!(
            send(&mut two, refused),
            Err(EntityError::WrongSize(refused))
        );
    }
}

#[test]
fn waits_for_a_reopening_that_is_known_and_near_only() {
    let mut two = two();
    let tomorrow = Passage {
        seconds: 1,
        open: Some(Schedule {
            starts: GameTime::from_seconds(SECONDS_PER_DAY),
            lasts: None,
            every: None,
        }),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(tomorrow))
        .expect("two systems");
    let ship = two.ship;
    two.world.set_transit(Transit {
        usual_patience: Some(HOUR),
        ..Transit::default()
    });
    assert_eq!(send(&mut two, ship), Err(EntityError::TooLong(ship)));

    two.world.set_transit(Transit::default());
    assert_eq!(send(&mut two, ship), Ok(SECONDS_PER_DAY + 1));
    two.days(2);

    assert_eq!(two.systems(ship), 1);
    assert!(two.world.voyage(ship).is_none());
}

#[test]
fn takes_another_way_when_the_passage_shuts_on_the_line() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    let jumper = teleport(&mut two, 9);
    let ships = ships(&mut two, 0);
    send(&mut two, ships[0]).expect("free");
    send(&mut two, jumper).expect("an hour");
    passage.access = Some(Access::Closed);
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");

    two.days(2);

    assert!(line(&two).is_empty());
    assert!(
        two.world
            .region(two.there.region)
            .is_some_and(|there| { there.entity(jumper).is_ok() })
    );
}

#[test]
fn leaves_the_line_on_a_new_order_and_stays_when_there_is_no_way() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    let ships = ships(&mut two, 2);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    two.world.leave_queue(ships[1]);
    assert_eq!(line(&two), ships[2..]);
    passage.access = Some(Access::Closed);
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");

    two.days(1);

    assert!(line(&two).is_empty());
    assert_eq!(two.systems(ships[2]), 1);
    assert!(two.world.voyage(ships[2]).is_none());
}

#[test]
fn offers_only_what_can_be_taken_the_soonest_first_and_travels_by_it() {
    let mut two = two();
    narrow(&mut two);
    let jumper = teleport(&mut two, 9);
    let ship = two.ship;
    send(&mut two, ship).expect("free");
    let (region, to) = (two.here.region, two.there);

    let offers = two.world.offers(&two.catalog, region, jumper, to);

    let means: Vec<_> = offers
        .expect("a traveller")
        .into_iter()
        .map(|o| o.means)
        .collect();
    assert_eq!(means, [Some("teleport".to_owned()), None]);
    two.world
        .travel(&two.catalog, region, jumper, to)
        .expect("a way");
    assert!(line(&two).is_empty(), "it jumped");
}

#[test]
fn is_saved_and_read_back_with_a_line() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }

    let photos = photo::Photos {
        core: photo::take_core(&two.world),
        regions: two
            .world
            .regions()
            .map(|region| (region.id(), photo::take_region(region)))
            .collect(),
    };
    two.world = photo::load(&photos).expect("a sound photo");

    assert_eq!(line(&two), ships[1..]);
}

#[test]
fn lets_in_by_order_of_arrival_whatever_the_identifiers() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 2);
    let order = [ships[0], ships[2], ships[1]];

    for ship in order {
        send(&mut two, ship).expect("in line");
    }

    assert_eq!(line(&two), order[1..]);
    assert_eq!(send(&mut two, ships[2]), Ok(HOUR + 1), "its place is kept");
}

#[test]
fn counts_the_opening_hours_in_the_wait_of_each_in_line() {
    let mut two = two();
    let passage = Passage {
        seconds: 1,
        open: Some(Schedule {
            starts: GameTime::from_seconds(0),
            lasts: Some(HOUR),
            every: Some(SECONDS_PER_DAY),
        }),
        flow: Some(Flow {
            at_once: 1,
            every: HOUR,
        }),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let ships = ships(&mut two, 2);

    let due: Vec<_> = ships.iter().map(|&ship| send(&mut two, ship)).collect();

    let day = SECONDS_PER_DAY;
    assert_eq!(due, [Ok(1), Ok(day + 1), Ok(2 * day + 1)]);
}

#[test]
fn goes_on_when_patience_names_an_unknown_value() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    two.world.set_transit(Transit {
        patience: Some(id(99)),
        ..Transit::default()
    });

    two.days(1);

    assert!(line(&two).is_empty());
}

#[test]
fn offers_an_endless_crossing_without_stopping() {
    let mut two = two();
    let jumper = teleport(&mut two, 9);
    let endless = Means {
        seconds: Some(u64::MAX),
        ..Means::default()
    };
    two.world.set_means("void", Some(endless));
    two.world.set_means("teleport", None);
    two.world.run_until(GameTime::from_seconds(5));
    let (region, to) = (two.here.region, two.there);

    let offers = two.world.offers(&two.catalog, region, jumper, to);

    assert!(!offers.expect("a traveller").is_empty());
}

#[test]
fn a_new_order_takes_a_traveller_out_of_its_line() {
    let mut two = two();
    narrow(&mut two);
    let jumper = teleport(&mut two, 9);
    let ship = two.ship;
    send(&mut two, ship).expect("free");
    send(&mut two, jumper).expect("in line");

    jump(&mut two, jumper).expect("within range");

    assert!(line(&two).is_empty());
}

#[test]
fn lets_in_as_many_at_once_as_it_says() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    passage.flow = Some(Flow {
        at_once: 2,
        every: HOUR,
    });
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let ships = ships(&mut two, 2);

    let due: Vec<_> = ships.iter().map(|&ship| send(&mut two, ship)).collect();

    assert_eq!(due, [Ok(1), Ok(1), Ok(HOUR + 1)]);
}

#[test]
fn gives_up_the_line_when_the_passage_slows_past_its_patience() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    two.world.set_transit(Transit {
        usual_patience: Some(HOUR),
        ..Transit::default()
    });
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    passage.flow = Some(Flow {
        at_once: 1,
        every: 3 * SECONDS_PER_DAY,
    });
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");

    two.days(1);

    assert!(line(&two).is_empty());
    assert_eq!(two.systems(ships[1]), 1);
}

#[test]
fn loses_its_place_when_it_has_gone_elsewhere() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    let aside = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, ships[1], aside);
    let (region, to) = (two.here.region, two.there);
    let offered = two.world.offers(&two.catalog, region, ships[1], to);
    offered.expect("a traveller");
    inside(&mut two.world, ships[1], two.here.place);

    two.days(1);

    assert!(line(&two).is_empty());
    assert!(two.world.voyage(ships[1]).is_none());
}

#[test]
fn dates_no_turn_before_the_passage_was_changed() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    passage.open = Some(Schedule {
        starts: GameTime::from_seconds(10 * SECONDS_PER_DAY),
        lasts: None,
        every: None,
    });
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let ships = ships(&mut two, 1);
    send(&mut two, ships[0]).expect("in line");
    two.days(5);
    passage.open = None;
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");

    send(&mut two, ships[1]).expect("in line");

    let departs = two.world.voyage(ships[0]).map(|voyage| voyage.departs);
    assert_eq!(departs, Some(GameTime::from_seconds(5 * SECONDS_PER_DAY)));
}

#[test]
fn stays_when_the_passage_it_waits_for_is_taken_away() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    two.world
        .set_passage(two.here, two.there, None)
        .expect("a passage to take away");

    two.days(1);

    assert!(line(&two).is_empty());
    assert_eq!(two.systems(ships[1]), 1);
}

#[test]
fn leaves_a_line_for_another_passage() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    let third = RegionId::new(2).expect("a small region");
    let far = Gate {
        region: third,
        place: born(&mut two.world, &two.catalog, third, PLAIN),
    };
    let passage = Passage {
        seconds: 1,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, far, Some(passage.clone()))
        .expect("two systems");

    let region = two.here.region;
    let sent = two.world.send(&two.catalog, region, ships[1], far);

    sent.expect("a free passage");
    assert!(line(&two).is_empty());
}

const APART: i64 = 1_000_000;
const ASIDE: u64 = 1_000;

// A jumper, ten kilometres an hour, halfway through a two-day passage that throws out.
fn inside_a_wormhole(two: &mut Two) -> (Id<Entity>, Passage) {
    two.world.set_star(two.here.region, Position::default());
    two.world
        .set_star(two.there.region, Position { x: APART, y: 0 });
    let passage = Passage {
        seconds: 2 * SECONDS_PER_DAY,
        collapses: Some(ASIDE),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let jumper = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, jumper, two.here.place);
    send(two, jumper).expect("a free passage");
    two.days(1);
    (jumper, passage)
}

#[test]
fn lets_those_the_owner_names_go_first() {
    let mut two = two();
    narrow(&mut two);
    let end = End {
        owner: None,
        first: Some(id(PASS)),
    };
    two.world.set_end(two.here, Some(end)).expect("a gate");
    let ships = ships(&mut two, 1);
    for &ship in &ships {
        send(&mut two, ship).expect("in line");
    }
    let bearer = born(&mut two.world, &two.catalog, two.here.region, BEARER);
    inside(&mut two.world, bearer, two.here.place);

    let due = send(&mut two, bearer);

    assert_eq!(due, Ok(HOUR + 1));
    assert_eq!(line(&two), [bearer, ships[1]]);
    assert_eq!(send(&mut two, ships[1]), Ok(2 * HOUR + 1));
}

#[test]
fn is_taken_only_when_both_ends_are_open_to_the_traveller() {
    for shut in [false, true] {
        let mut two = two();
        let gate = if shut { two.there } else { two.here };
        let region = two.world.region_mut(gate.region);
        region
            .set_access(gate.place, Some(Access::Reserved(id(PASS))))
            .expect("a place");
        let ship = two.ship;

        let sent = send(&mut two, ship);

        assert!(sent.is_err(), "far end: {shut}");
        assert_eq!(two.systems(ship), 1);
    }
}

#[test]
fn throws_out_beside_the_way_when_it_shuts_and_goes_on_through_the_void() {
    let mut two = two();
    let (jumper, _) = inside_a_wormhole(&mut two);
    two.world
        .set_passage(two.here, two.there, None)
        .expect("a passage to take away");

    two.days(1);

    let voyage = two.world.voyage(jumper).expect("in the void");
    let thrown = voyage.adrift.expect("thrown out");
    assert!(thrown.x > 0 && thrown.x < APART, "{thrown:?}");
    assert!(
        thrown.y != 0 && thrown.y.unsigned_abs() <= ASIDE,
        "{thrown:?}"
    );
    assert_eq!(voyage.departs.seconds(), SECONDS_PER_DAY);
    two.days(3);
    assert_eq!(two.systems(jumper), 1);
}

#[test]
fn keeps_who_is_inside_when_nothing_shuts_on_it() {
    let mut two = two();
    let (jumper, passage) = inside_a_wormhole(&mut two);
    let longer = Passage {
        seconds: 3 * SECONDS_PER_DAY,
        ..passage.clone()
    };
    two.world
        .set_passage(two.here, two.there, Some(longer))
        .expect("two systems");

    two.days(1);

    assert!(two.world.voyage(jumper).is_none());
    assert_eq!(two.systems(jumper), 1);
}

#[test]
fn does_not_enter_one_that_would_shut_before_the_other_side() {
    let mut two = two();
    let mut passage = Passage {
        seconds: 2 * SECONDS_PER_DAY,
        open: Some(Schedule {
            starts: GameTime::from_seconds(0),
            lasts: Some(HOUR),
            every: Some(SECONDS_PER_DAY),
        }),
        collapses: Some(ASIDE),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let ship = two.ship;
    assert_eq!(
        send(&mut two, ship),
        Err(EntityError::Shut(two.there.place))
    );

    passage.collapses = None;
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");

    assert_eq!(send(&mut two, ship), Ok(2 * SECONDS_PER_DAY));
}

#[test]
fn turns_back_the_whole_way_after_being_thrown_out() {
    let mut two = two();
    let (jumper, _) = inside_a_wormhole(&mut two);
    let region = two.world.region_mut(two.there.region);
    region
        .set_access(two.there.place, Some(Access::Closed))
        .expect("a place");
    two.world
        .set_passage(two.here, two.there, None)
        .expect("a passage to take away");
    two.days(4);
    let now = two.world.now();

    let back = two.world.turn_back(&two.catalog, jumper);

    assert_eq!(back, Ok(now.after(100 * HOUR)));
}

#[test]
fn carries_over_one_too_small_to_cross_alone() {
    let mut two = two();
    two.world.set_transit(Transit {
        size: Some(id(LOAD)),
        ..Transit::default()
    });
    let passage = Passage {
        seconds: 1,
        sizes: Sizes {
            smallest: Some(points(1)),
            largest: None,
        },
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let ferry = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, ferry, two.here.place);
    let ship = two.ship;
    assert_eq!(send(&mut two, ship), Err(EntityError::WrongSize(ship)));
    inside(&mut two.world, ship, ferry);

    send(&mut two, ferry).expect("large enough");
    two.days(1);

    let there = two.world.region(two.there.region).expect("a system");
    let carried = there.entity(ship).expect("arrived aboard");
    assert_eq!(carried.located_in_id, Some(ferry));
}

// Open from that hour, for that long, every day, and throwing out who is inside when it shuts.
fn daily(two: &mut Two, from: u64, lasts: u64, seconds: u64) -> Passage {
    let passage = Passage {
        seconds,
        open: Some(Schedule {
            starts: GameTime::from_seconds(from),
            lasts: Some(lasts),
            every: Some(SECONDS_PER_DAY),
        }),
        collapses: Some(ASIDE),
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    passage
}

#[test]
fn waits_for_an_opening_long_enough_for_the_whole_crossing() {
    let mut two = two();
    daily(&mut two, 0, 10 * HOUR, 5 * HOUR);
    two.world.run_until(GameTime::from_seconds(6 * HOUR));
    let ship = two.ship;

    assert_eq!(send(&mut two, ship), Ok(SECONDS_PER_DAY + 5 * HOUR));
}

#[test]
fn shuts_on_who_is_inside_when_closed_or_when_its_hours_end() {
    for closed in [true, false] {
        let mut two = two();
        let (jumper, mut passage) = inside_a_wormhole(&mut two);
        if closed {
            passage.access = Some(Access::Closed);
        } else {
            passage.open = Some(Schedule {
                starts: GameTime::from_seconds(0),
                lasts: Some(30 * HOUR),
                every: None,
            });
        }
        two.world
            .set_passage(two.here, two.there, Some(passage.clone()))
            .expect("two systems");

        two.days(1);

        let voyage = two.world.voyage(jumper).expect("in the void");
        let hour = if closed { 24 } else { 30 };
        assert!(voyage.adrift.is_some(), "closed: {closed}");
        assert_eq!(voyage.departs.seconds(), hour * HOUR, "closed: {closed}");
    }
}

#[test]
fn does_not_turn_back_into_one_that_would_shut_on_it() {
    let mut two = two();
    daily(&mut two, 0, 10 * HOUR, 2 * HOUR);
    let ship = two.ship;
    send(&mut two, ship).expect("open");
    let region = two.world.region_mut(two.there.region);
    region
        .set_access(two.there.place, Some(Access::Closed))
        .expect("a place");
    for hour in [9, 12] {
        two.world.run_until(GameTime::from_seconds(hour * HOUR));

        let back = two.world.turn_back(&two.catalog, ship);

        assert_eq!(back, Err(EntityError::Shut(two.here.place)), "{hour}");
    }
}

#[test]
fn refuses_a_passage_that_opens_past_the_end_of_time() {
    let mut two = two();
    let never = Passage {
        open: Some(Schedule {
            starts: GameTime::from_seconds(u64::MAX - 10),
            lasts: Some(HOUR),
            every: None,
        }),
        ..Passage::default()
    };

    let set = two.world.set_passage(two.here, two.there, Some(never));

    assert!(set.is_err());
}

#[test]
fn is_saved_with_its_ends_and_who_was_thrown_out() {
    let mut two = two();
    let end = End {
        owner: Some(two.ship),
        first: Some(id(PASS)),
    };
    two.world.set_end(two.here, Some(end)).expect("a gate");
    let (jumper, _) = inside_a_wormhole(&mut two);
    two.world
        .set_passage(two.here, two.there, None)
        .expect("a passage to take away");

    for _ in 0..2 {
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
    }

    assert_eq!(two.world.end(two.here), Some(&end));
    assert!(
        two.world
            .voyage(jumper)
            .expect("in the void")
            .adrift
            .is_some()
    );
}

#[test]
fn crosses_the_void_in_the_quickest_of_its_modes() {
    let [plain, fast] = [
        Vec::new(),
        vec![Mode {
            speed: id(FAST),
            handling: Default::default(),
            clear_of: None,
            lowers_shields: false,
            danger: 1,
        }],
    ]
    .map(|modes| {
        let mut two = two();
        two.catalog = catalog_with(Rules { modes, ..rules() });
        let jumper = teleport(&mut two, 1);
        // A thousand kilometres apart: a void that can be crossed at such speeds.
        let near = Position { x: 1_000_000, y: 0 };
        two.world.set_star(two.there.region, near);
        two.world.set_means(
            "void",
            Some(Means {
                range: None,
                load: None,
                seconds: None,
                through: None,
            }),
        );
        let (region, to) = (two.here.region, two.there);
        let due = two.world.cross(&two.catalog, region, jumper, "void", to);
        due.expect("a way through the void").seconds()
    });

    // A hundred kilometres an hour instead of ten.
    assert_eq!([plain, fast], [360_000, 36_000]);
}

#[test]
fn drifts_in_its_quickest_mode_after_being_thrown_out() {
    let [plain, fast] = [
        Vec::new(),
        vec![Mode {
            speed: id(FAST),
            handling: Default::default(),
            clear_of: None,
            lowers_shields: false,
            danger: 1,
        }],
    ]
    .map(|modes| {
        let mut two = two();
        two.catalog = catalog_with(Rules { modes, ..rules() });
        let (jumper, _) = inside_a_wormhole(&mut two);
        // Farther than a day of drifting, whatever the mode.
        let far = Position {
            x: 20_000_000,
            y: 0,
        };
        two.world.set_star(two.there.region, far);
        two.world
            .set_passage(two.here, two.there, None)
            .expect("a passage to take away");
        two.days(1);
        let voyage = two.world.voyage(jumper).expect("adrift");
        voyage.arrives.seconds() - two.world.now().seconds()
    });

    // Some 10 000 km at a hundred kilometres an hour, where it was ten.
    assert!(fast < plain / 5, "{fast} {plain}");
}

#[test]
fn takes_only_who_has_what_the_passage_asks_for() {
    let mut two = two();
    let passage = Passage {
        seconds: SECONDS_PER_DAY,
        accepts: vec![Accepted::Number {
            property: id(FAST),
            at_least: points(0),
        }],
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let jumper = born(&mut two.world, &two.catalog, two.here.region, JUMPER);
    inside(&mut two.world, jumper, two.here.place);

    assert_eq!(two.send(), Err(EntityError::NotAccepted(two.ship)));
    assert!(send(&mut two, jumper).is_ok());
}

#[test]
fn lets_no_one_wait_for_ever_behind_those_served_first() {
    let mut two = two();
    let mut passage = narrow(&mut two);
    passage.flow = Some(Flow {
        at_once: 1,
        every: SECONDS_PER_DAY,
    });
    two.world
        .set_passage(two.here, two.there, Some(passage.clone()))
        .expect("two systems");
    let end = End {
        owner: None,
        first: Some(id(PASS)),
    };
    two.world.set_end(two.here, Some(end)).expect("a gate");
    two.world.set_transit(Transit {
        usual_patience: Some(3 * SECONDS_PER_DAY),
        ..Transit::default()
    });
    let ordinary = two.ship;
    let bearer = |two: &mut Two| {
        let ship = born(&mut two.world, &two.catalog, two.here.region, BEARER);
        inside(&mut two.world, ship, two.here.place);
        send(two, ship).expect("served first");
    };
    bearer(&mut two);
    send(&mut two, ordinary).expect("a day of wait");

    for _ in 0..5 {
        bearer(&mut two);
        two.days(1);
    }

    assert!(!line(&two).contains(&ordinary));
    assert_eq!(two.systems(ordinary), 1);
    assert!(two.world.voyage(ordinary).is_none());
}

#[test]
fn takes_who_has_one_of_the_things_it_accepts() {
    let number = |at_least| Accepted::Number {
        property: id(FAST),
        at_least: points(at_least),
    };
    let tag = Accepted::Tag(id(PASS));
    // A jumper holds 100 of the number, a bearer has the tag, a plain ship neither.
    for (accepts, who, passes) in [
        (vec![number(100)], JUMPER, true),
        (vec![number(101)], JUMPER, false),
        (vec![number(101), tag], BEARER, true),
        (vec![number(101), tag], JUMPER, false),
        (vec![tag], PLAIN, false),
        (vec![], PLAIN, true),
    ] {
        let mut two = two();
        let passage = Passage {
            seconds: 1,
            accepts: accepts.clone(),
            ..Passage::default()
        };
        two.world
            .set_passage(two.here, two.there, Some(passage))
            .expect("two systems");
        let ship = born(&mut two.world, &two.catalog, two.here.region, who);
        inside(&mut two.world, ship, two.here.place);

        let sent = send(&mut two, ship);

        assert_eq!(sent.is_ok(), passes, "{accepts:?} {who}");
    }
}

#[test]
fn lives_its_days_aboard_on_the_way() {
    let mut two = two();
    let sailor = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, sailor, two.ship);
    two.send().expect("an open passage");

    // What lasts a day is over before getting there.
    let now = two.world.now();
    let catalog = two.catalog.clone();
    let lulled = |load: &mut Region| load.add_effect(&catalog, sailor, id(2), now);
    two.world.aboard_of(two.ship, lulled).expect("aboard");
    two.days(1);

    let load = two.world.voyage(two.ship).expect("under way").load();
    assert!(load.effects(&catalog, sailor).expect("aboard").is_empty());
}

#[test]
fn gives_who_is_born_aboard_a_name_of_its_own_and_lands_it_too() {
    let mut two = two();
    two.send().expect("an open passage");
    let now = two.world.now();
    let catalog = &two.catalog;
    let born_aboard = two
        .world
        .aboard_of(two.ship, |load| load.create(catalog, None, id(PLAIN), now))
        .expect("aboard");
    let born_behind = born(&mut two.world, &two.catalog, two.here.region, PLAIN);

    two.days(2);

    assert_ne!(born_aboard, born_behind);
    let there = two.world.region(two.there.region).expect("a system");
    let landed = there.entity(born_aboard).expect("arrived");
    assert_eq!(landed.located_in_id, Some(two.there.place));
}

#[test]
fn never_lets_who_leads_a_voyage_end_in_a_larger_group() {
    let mut two = two();
    let region = two.world.region_mut(two.here.region);
    region.make_group(two.ship, 5).expect("a group");
    // Long enough for the day on which groups are sorted.
    let long = Passage {
        seconds: 60 * SECONDS_PER_DAY,
        ..Passage::default()
    };
    two.world
        .set_passage(two.here, two.there, Some(long))
        .expect("two systems");
    two.send().expect("an open passage");
    let now = two.world.now();
    let catalog = two.catalog.clone();
    let crowd = |load: &mut Region| {
        let other = load.create(&catalog, None, id(PLAIN), now)?;
        load.make_group(other, 10)?;
        Ok(other)
    };
    let other = two.world.aboard_of(two.ship, crowd).expect("aboard");

    two.days(31);

    let load = two.world.voyage(two.ship).expect("under way").load();
    assert_eq!(load.entity(two.ship).expect("leads").ended_at, None);
    assert!(load.entity(other).expect("noted").ended_at.is_some());
    assert_eq!(load.group(two.ship).expect("a group").headcount, 15);
}

#[test]
fn loses_its_place_when_it_left_and_came_back_before_another_order() {
    let mut two = two();
    narrow(&mut two);
    let ships = ships(&mut two, 2);
    for &ship in &ships[..3] {
        send(&mut two, ship).expect("in line");
    }
    let aside = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, ships[2], aside);

    let newcomer = born(&mut two.world, &two.catalog, two.here.region, PLAIN);
    inside(&mut two.world, newcomer, two.here.place);
    send(&mut two, newcomer).expect("in line");
    inside(&mut two.world, ships[2], two.here.place);

    assert_eq!(line(&two), [ships[1], newcomer]);
}
