use super::*;
use crate::catalog::records::Scope;
use crate::id::RegionId;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(number: i64) -> Value {
    Value::from_points(number).expect("small")
}

fn rules() -> Rules {
    Rules {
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
        levels: [16, 46, 71, 89].map(points).to_vec(),
        resistance: points(125),
        reactions: vec![0; 9],
        max_intensity: 4,
        max_sensitivity: 2,
        turn_keeps: 70,
        slowest: 5,
        calm_days: 60,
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
    }
}

fn link(number: u64, lasting: Option<u16>, theme: Option<&str>) -> Link {
    Link {
        id: id(number),
        name: number.to_string(),
        intensity_property_id: id(1),
        sensitivity_property_id: None,
        changed_property_id: id(2),
        coefficient: points(1),
        scope: Scope::Itself,
        replaces_copy: false,
        here: false,
        place_property_id: None,
        response: Default::default(),
        wear: lasting.map(|lasting| Wear {
            lasting,
            worsens: Default::default(),
            days: 60,
            recover_days: 180,
            days_property_id: None,
            theme: theme.map(str::to_owned),
        }),
    }
}

// The days until 95 % of a push is got used to.
fn days_to_get_used(push: Value, days: u32) -> u32 {
    let mut habit = 0;
    let mut passed = 0;
    while habit < fine(push) / 100 * 95 {
        habit = next_habit(habit, push, days, days);
        passed += 1;
    }
    passed
}

#[test]
fn gets_used_to_a_push_and_arrives() {
    let mut habit = 0;
    for _ in 0..2_000 {
        habit = next_habit(habit, points(40), 60, 180);
    }

    assert_eq!(habit / FINE, points(40).thousandths());
}

// Three times `days`, over two months as over a thousand years.
#[test]
fn takes_three_times_its_days_however_long_they_are() {
    for days in [60, 36_400, 364_000] {
        for push in [points(1), points(40)] {
            let passed = days_to_get_used(push, days);

            let expected = days * 3;
            assert!(
                passed.abs_diff(expected) <= expected / 50,
                "{days} days: {passed}"
            );
        }
    }
}

#[test]
fn takes_longer_to_forget_than_to_get_used() {
    let used = next_habit(0, points(36), 60, 180);
    let forgotten = next_habit(fine(points(36)), Value::ZERO, 60, 180);

    assert_eq!(used, fine(points(36)) / 60);
    assert_eq!(forgotten, fine(points(36)) - fine(points(36)) / 180);
}

#[test]
fn leaves_of_an_old_push_what_lasts_and_makes_one_that_worsens_grow() {
    let (worn_out, worse) = (link(1, Some(40), None), link(2, Some(250), None));
    let plain = link(3, None, None);
    let pushes = [
        (&worn_out, points(40)),
        (&worse, points(10)),
        (&plain, points(25)),
    ];

    let added = worn(&rules(), &pushes, &[fine(points(40)), fine(points(10)), 0]);

    assert_eq!(added, [points(-24), points(15), Value::ZERO]);
}

#[test]
fn keeps_a_push_the_other_way_in_its_direction() {
    let soothing = link(1, Some(50), None);

    let added = worn(&rules(), &[(&soothing, points(-10))], &[fine(points(-10))]);

    assert_eq!(added, [points(5)]);
}

#[test]
fn wakes_a_worn_push_a_little_when_one_of_its_theme_is_new() {
    let army = link(1, Some(40), Some("war"));
    let war = link(2, Some(100), Some("war"));
    let hunger = link(3, Some(100), Some("food"));
    let habits = [fine(points(40)), 0];
    let mut rules = rules();
    rules.revive = 10;

    let by_war = worn(&rules, &[(&army, points(40)), (&war, points(30))], &habits);
    let by_hunger = worn(
        &rules,
        &[(&army, points(40)), (&hunger, points(30))],
        &habits,
    );

    assert_eq!(by_war, [points(-21), Value::ZERO]);
    assert_eq!(by_hunger, [points(-24), Value::ZERO]);
}

#[test]
fn wakes_nothing_when_the_new_push_soothes() {
    let army = link(1, Some(40), Some("war"));
    let truce = link(2, Some(100), Some("war"));
    let pushes = [(&army, points(40)), (&truce, points(-30))];

    let added = worn(&rules(), &pushes, &[fine(points(40)), 0]);

    assert_eq!(added, [points(-24), Value::ZERO]);
}

#[test]
fn shortens_or_stretches_the_days_within_the_bounds() {
    let rules = rules();

    assert_eq!(days_for(&rules, 60, 200, Stretch::Shorter), 30);
    assert_eq!(days_for(&rules, 60, 50, Stretch::Shorter), 120);
    assert_eq!(days_for(&rules, 60, 200, Stretch::Longer), 120);
    assert_eq!(days_for(&rules, 60, 0, Stretch::Shorter), 240);
    assert_eq!(days_for(&rules, 60, 9_000, Stretch::Longer), 240);
}
