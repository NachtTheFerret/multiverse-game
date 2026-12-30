use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Link, Profile, ProfileType, Property, PropertyKind, PropertyRule, Rules, Scope,
};
use crate::id::RegionId;
use crate::region::entity::OwnValue;
use crate::time::GameTime;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

// Properties 1 and 3 give intensity, 2 receives, 3 is also how much one cares. Places lack 3.
// Property 4 is the number of a place that scales what contacts push.
fn catalog() -> Catalog {
    let property = |number: u64| Property {
        id: id(number),
        name: format!("p{number}"),
        kind: PropertyKind::Bar,
        carried_by: Carrier::Mind,
        default_min: points(-100),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    };
    let kind = |number: u64, properties: &[u64]| ProfileType {
        id: id(number),
        name: format!("t{number}"),
        properties: properties.iter().map(|&p| id(p)).collect(),
    };
    let profile = |number: u64| Profile {
        id: id(number),
        name: format!("profile {number}"),
        type_id: id(number),
        family_id: None,
        parent_id: None,
        values: Default::default(),
        tags: Vec::new(),
        effects: Default::default(),
        trigger_id: None,
        aims: false,
        kept: false,
        rooms: Vec::new(),
    };
    let scopes = [
        Scope::Itself,
        Scope::Contents,
        Scope::Contacts,
        Scope::Container,
    ];
    // Two properties give intensity, so that a crowd of one is not taken for the other's.
    let both = [1, 3]
        .into_iter()
        .flat_map(|from| scopes.map(|scope| (from, scope)));
    let links = both.zip(1..).map(|((from, scope), number)| Link {
        id: id(number),
        name: format!("l{number}"),
        intensity_property_id: id(from),
        sensitivity_property_id: Some(id(3)),
        changed_property_id: id(2),
        coefficient: points(number.cast_signed()),
        scope,
        replaces_copy: false,
        here: false,
        place_property_id: (scope == Scope::Contacts).then(|| id(4)),
        response: Default::default(),
        wear: None,
    });
    // Takes away the property that gives the intensity, once gained.
    let mut numbed = Profile {
        parent_id: Some(id(1)),
        ..profile(1)
    };
    (numbed.id, numbed.name) = (id(4), "numbed".into());
    let without = PropertyRule {
        has: Some(false),
        ..PropertyRule::default()
    };
    numbed.values.insert(id(1), without);
    let counted = Property {
        kind: PropertyKind::Number,
        default_min: points(0),
        ..property(4)
    };
    // Half as much again as its reference.
    let fifteen = PropertyRule {
        base: Some(points(15)),
        ..PropertyRule::default()
    };
    let profile = |number| {
        let mut row = profile(number);
        row.values.insert(id(4), fifteen);
        row
    };
    // The root of a type of its own.
    let mut silent = profile(5);
    silent.name = "silent".into();
    silent.values.remove(&id(4));
    Catalog::new(Rows {
        properties: (1..=3).map(property).chain([counted]).collect(),
        types: vec![
            kind(1, &[1, 2, 3, 4]),
            kind(2, &[1, 2, 4]),
            kind(3, &[2, 4]),
            ProfileType {
                id: id(5),
                name: "silent".into(),
                ..kind(1, &[1, 2, 3, 4])
            },
        ],
        profiles: (1..=3).map(profile).chain([numbed, silent]).collect(),
        links: links.collect(),
        rules: Some(Rules {
            bar: Rules::default_bar(),
            speed_property_id: None,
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
            reactions: vec![-2_000, -1_500, -1_000, -500, 0, 500, 1_000, 1_500, 2_000],
            max_intensity: 4,
            max_sensitivity: 2,
            turn_keeps: 70,
            slowest: 10,
            calm_days: 20,
            revive: 17,
            most_lasting: 300,
            days_ratio: Rules::default_days_ratio(),
            risk_ratio: Rules::default_risk_ratio(),
            author_days: Rules::default_author_days(),
            fact_years: Rules::default_fact_years(),
            tally_days: Rules::default_tally_days(),
            most_strikes: 24,
            effect_packets: Rules::default_effect_packets(),
            sorting_days: Rules::default_sorting_days(),
            split_share: Rules::default_split_share(),
            split_segment: Rules::default_split_segment(),
            groups_per_place: Rules::default_groups_per_place(),
            merge_gap: Rules::default_merge_gap(),
            crowd_curve: Rules::default_crowd_curve(),
            crowd_habit_property_id: None,
            arrived: 1,
            speed_ratio: [25, 400],
            day_factors: Rules::default_day_factors(),
        }),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

// Places, people who live in one and are in another or nowhere, and things without the property
// that gives the intensity.
fn region(catalog: &Catalog) -> (Region, Vec<Id<Entity>>) {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born: Vec<Id<Entity>> = Vec::new();
    for number in 0..24_u64 {
        let profile = match number {
            0..4 => 2,
            _ if number % 7 == 0 => 3,
            _ => 1,
        };
        let entity = region
            .create(catalog, None, id(profile), GameTime::START)
            .expect("a known profile");
        born.push(entity);
    }
    for (number, &entity) in born.iter().enumerate().skip(1) {
        let home = born[number % 4];
        if home != entity {
            region.set_home(entity, Some(home)).expect("no loop");
        }
        if number % 5 != 0 && born[number % 3] != entity {
            region
                .set_location(entity, Some(born[number % 3]))
                .expect("a place");
        }
    }
    for (number, &entity) in born.iter().enumerate() {
        let value = |seed: usize| points(((number * seed) % 200).cast_signed() as i64 - 100);
        for (property, seed) in [(1, 37), (3, 53)] {
            let own = OwnValue {
                base: Some(value(seed)),
                value: value(seed),
            };
            region.values.insert((entity, id(property)), own);
        }
    }
    (region, born)
}

#[test]
fn adds_up_a_crowd_once_as_naming_every_source_does() {
    let catalog = catalog();
    let (region, born) = region(&catalog);
    let mut reading = Reading::new(&region, &catalog);
    let mut amounts = Vec::new();
    let mut pushed = 0;
    let mut scaled = 0;

    for &entity in &born {
        let row = region.entity(entity).expect("born");
        reading
            .amounts(row, id(2), &mut amounts)
            .expect("a sound region");
        let named = region
            .pushes(&catalog, entity, id(2))
            .expect("a sound region");

        scaled += named.iter().filter(|push| push.place == 1_500).count();
        let named: Vec<_> = named.iter().map(|push| push.amount).collect();
        let found: Vec<_> = amounts.iter().map(|&(_, amount)| amount).collect();
        assert_eq!(found, named, "entity {entity:?}");
        pushed += found.iter().filter(|&&a| a != Value::ZERO).count();
    }

    assert!(
        pushed > 20,
        "the world is too quiet to prove anything: {pushed}"
    );
    assert!(scaled > 0, "no place scaled any push");
}

#[test]
fn pushes_in_full_in_a_place_whose_number_was_never_written() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born = |profile| {
        region
            .create(&catalog, None, id(profile), GameTime::START)
            .expect("a known profile")
    };
    let (room, one, other) = (born(5), born(1), born(1));
    for person in [one, other] {
        region.set_location(person, Some(room)).expect("a place");
        let own = OwnValue {
            base: Some(points(50)),
            value: points(50),
        };
        region.values.insert((person, id(1)), own);
    }
    let row = region.entity(one).expect("born");

    let pushes = region
        .pushes(&catalog, row.id, id(2))
        .expect("a sound region");

    assert!(!pushes.is_empty());
    assert!(pushes.iter().all(|push| push.place == 1_000), "{pushes:?}");
}

#[test]
fn counts_once_who_lives_in_a_place_and_stays_there() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born = || {
        region
            .create(&catalog, None, id(1), GameTime::START)
            .expect("a known profile")
    };
    let (house, person) = (born(), born());
    region.set_home(person, Some(house)).expect("no loop");
    region.set_location(person, Some(house)).expect("a place");

    let reading = Reading::new(&region, &catalog);

    assert_eq!(reading.inside.get(&house), Some(&vec![person]));
}

#[test]
fn leaves_out_of_a_crowd_who_lost_the_property_after_birth() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born = || {
        region
            .create(&catalog, None, id(1), GameTime::START)
            .expect("a known profile")
    };
    let (house, one, other) = (born(), born(), born());
    for person in [one, other] {
        region.set_location(person, Some(house)).expect("a place");
    }
    region
        .add_profile(&catalog, other, id(4), GameTime::START)
        .expect("a known profile");

    let mut reading = Reading::new(&region, &catalog);
    let row = region.entity(one).expect("born");
    let mut amounts = Vec::new();
    reading
        .amounts(row, id(2), &mut amounts)
        .expect("a sound region");

    // Of the first property, only its own and the one from its place; of the second, also the
    // one from the person around.
    let named = region.pushes(&catalog, one, id(2)).expect("a sound region");
    assert_eq!((amounts.len(), named.len()), (5, 5));
}
