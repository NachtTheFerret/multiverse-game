use super::*;
use crate::catalog::records::Sway;
use crate::catalog::records::{
    Action, Condition, Deed, Effect, Link, More, PaceOf, Pacing, Rules, Scope, Stretch, TagMode,
    Target, Test, Trigger, Wear,
};
use crate::catalog::records::{Carrier, Gesture, ProfileTag, PropertyRule, Visibility};
use crate::id::RegionId;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn bar(counter: u64, name: &str) -> Property {
    Property {
        id: id(counter),
        name: name.to_owned(),
        kind: PropertyKind::Bar,
        carried_by: Carrier::Mind,
        default_min: points(-100),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    }
}

fn profile(counter: u64, name: &str, parent: Option<u64>) -> Profile {
    Profile {
        id: id(counter),
        name: name.to_owned(),
        type_id: id(1),
        family_id: None,
        parent_id: parent.map(id),
        values: BTreeMap::new(),
        tags: Vec::new(),
        effects: Default::default(),
        trigger_id: None,
        aims: false,
        kept: false,
        rooms: Vec::new(),
    }
}

fn rows() -> Rows {
    Rows {
        properties: vec![bar(1, "piety")],
        types: vec![ProfileType {
            id: id(1),
            name: "character".to_owned(),
            properties: BTreeSet::from([id(1)]),
        }],
        profiles: vec![profile(1, "root", None), profile(2, "elf", Some(1))],
        ..Rows::default()
    }
}

fn rule(base: Option<i64>, min: Option<i64>, max: Option<i64>) -> PropertyRule {
    PropertyRule {
        base: base.map(points),
        min: min.map(points),
        max: max.map(points),
        speed: None,
        has: None,
    }
}

fn reason_of(rows: Rows) -> &'static str {
    match Catalog::new(rows) {
        Err(CatalogError::Bounds { reason, .. }) => reason,
        other => panic!("expected a refusal about limits, got {other:?}"),
    }
}

#[test]
fn takes_each_limit_from_the_nearest_profile_that_sets_it() {
    let mut rows = rows();
    rows.profiles[0]
        .values
        .insert(id(1), rule(None, Some(-50), Some(50)));
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, None, Some(20)));

    let catalog = Catalog::new(rows).expect("limits that hold");

    let piety = catalog.property(id(1)).expect("piety");
    let limits = catalog.limits(id(2), piety);
    assert_eq!(
        (limits.min, limits.max, limits.speed),
        (points(-50), points(20), points(4))
    );
}

#[test]
fn refuses_a_parent_loop() {
    let mut rows = rows();
    rows.profiles.push(profile(3, "a", Some(4)));
    rows.profiles.push(profile(4, "b", Some(3)));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::ParentLoop("a".to_owned()))
    );
}

#[test]
fn refuses_an_unknown_identifier() {
    let mut rows = rows();
    rows.profiles[1].tags.push(ProfileTag {
        tag_id: id(9),
        gesture: Gesture::Gives,
        visibility: Visibility::Visible,
    });

    let refused = Catalog::new(rows);

    assert_eq!(
        refused,
        Err(CatalogError::Unknown {
            name: "elf".to_owned(),
            table: "tag"
        })
    );
}

#[test]
fn refuses_a_name_used_twice() {
    let mut rows = rows();
    rows.properties.push(bar(2, "piety"));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::Twice {
            table: "property",
            name: "piety".to_owned()
        })
    );
}

#[test]
fn refuses_a_second_root_for_a_type() {
    let mut rows = rows();
    rows.profiles.push(profile(3, "stray", None));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::Roots {
            name: "character".to_owned(),
            roots: 2
        })
    );
}

#[test]
fn refuses_a_parent_of_another_type() {
    let mut rows = rows();
    rows.types.push(ProfileType {
        id: id(2),
        name: "place".to_owned(),
        properties: BTreeSet::new(),
    });
    let mut town = profile(3, "town", Some(1));
    town.type_id = id(2);
    rows.profiles.push(town);

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::OtherType("town".to_owned()))
    );
}

#[test]
fn refuses_a_minimum_above_the_maximum() {
    let mut rows = rows();
    // Each profile is fine alone: the child's minimum passes the parent's maximum.
    rows.profiles[0]
        .values
        .insert(id(1), rule(None, None, Some(10)));
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, Some(11), None));

    assert_eq!(reason_of(rows), "the minimum is above the maximum");
}

#[test]
fn accepts_a_starting_value_on_its_limit() {
    let mut rows = rows();
    rows.profiles[1]
        .values
        .insert(id(1), rule(Some(100), None, None));

    assert!(Catalog::new(rows).is_ok());
}

#[test]
fn refuses_a_starting_value_outside_its_limits() {
    let mut rows = rows();
    rows.profiles[1]
        .values
        .insert(id(1), rule(Some(101), None, None));

    assert_eq!(reason_of(rows), "the starting value is outside its limits");
}

#[test]
fn refuses_a_bar_wider_than_a_bar() {
    let mut rows = rows();
    rows.properties[0].default_max = points(101);

    assert_eq!(reason_of(rows), "a bar stays within the bounds of bars");
}

#[test]
fn refuses_an_inherited_value_outside_the_limits_of_a_child() {
    let mut rows = rows();
    rows.profiles[0]
        .values
        .insert(id(1), rule(Some(50), None, None));
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, None, Some(20)));

    assert_eq!(reason_of(rows), "the starting value is outside its limits");
}

#[test]
fn names_a_profile_of_the_loop_and_not_one_below_it() {
    let mut rows = rows();
    rows.profiles.push(profile(3, "below", Some(4)));
    rows.profiles.push(profile(4, "a", Some(5)));
    rows.profiles.push(profile(5, "b", Some(4)));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::ParentLoop("a".to_owned()))
    );
}

#[test]
fn refuses_a_number_below_zero() {
    let mut rows = rows();
    rows.properties[0].kind = PropertyKind::Number;

    assert_eq!(reason_of(rows), "a number starts at zero or above");
}

#[test]
fn refuses_a_profile_minimum_below_zero_for_a_number() {
    let mut rows = rows();
    rows.properties[0].kind = PropertyKind::Number;
    rows.properties[0].default_min = points(0);
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, Some(-1), None));

    assert_eq!(reason_of(rows), "a number starts at zero or above");
}

#[test]
fn refuses_a_negative_speed() {
    let mut rows = rows();
    rows.properties[0].default_speed = points(-1);

    assert_eq!(reason_of(rows), "a speed cannot be negative");
}

#[test]
fn refuses_a_reference_of_zero() {
    let mut rows = rows();
    rows.properties[0].reference = points(0);

    assert_eq!(reason_of(rows), "the reference must be above zero");
}

#[test]
fn refuses_a_family_of_another_type() {
    let mut rows = rows();
    rows.types.push(ProfileType {
        id: id(2),
        name: "place".to_owned(),
        properties: BTreeSet::new(),
    });
    let mut town = profile(3, "town", None);
    town.type_id = id(2);
    rows.profiles.push(town);
    rows.families.push(ProfileFamily {
        id: id(1),
        type_id: id(2),
        name: "size".to_owned(),
    });
    rows.profiles[1].family_id = Some(id(1));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::OtherType("elf".to_owned()))
    );
}

#[test]
fn refuses_a_tag_listed_twice_on_a_profile() {
    let mut rows = rows();
    rows.tags.push(Tag {
        id: id(1),
        name: "alive".to_owned(),
    });
    let alive = ProfileTag {
        tag_id: id(1),
        gesture: Gesture::Gives,
        visibility: Visibility::Visible,
    };
    rows.profiles[1].tags = vec![alive, alive];

    assert!(matches!(
        Catalog::new(rows),
        Err(CatalogError::Twice { .. })
    ));
}

#[test]
fn refuses_a_value_for_a_property_the_type_does_not_have() {
    let mut rows = rows();
    rows.types[0].properties.clear();
    rows.profiles[1]
        .values
        .insert(id(1), rule(Some(5), None, None));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::NotOfType {
            profile: "elf".to_owned(),
            property: "piety".to_owned()
        })
    );
}

fn linked(change: impl FnOnce(&mut Link)) -> Rows {
    let mut link = Link {
        id: id(1),
        name: "pull".to_owned(),
        intensity_property_id: id(1),
        sensitivity_property_id: None,
        changed_property_id: id(1),
        coefficient: points(5),
        scope: Scope::Contents,
        replaces_copy: false,
        here: false,
        place_property_id: None,
        response: Default::default(),
        wear: None,
    };
    change(&mut link);
    Rows {
        rules: Some(sound_rules()),
        links: vec![link],
        triggers: Vec::new(),
        ..rows()
    }
}

fn sound_rules() -> Rules {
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
        levels: vec![points(16), points(46), points(71), points(89)],
        resistance: points(125),
        reactions: vec![0; 9],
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
    }
}

fn refusal(rows: Rows) -> String {
    Catalog::new(rows).expect_err("refused").to_string()
}

#[test]
fn refuses_rules_that_values_cannot_follow() {
    let mut falling = linked(|_| {});
    falling.rules = Some(Rules {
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
        levels: vec![points(16), points(16), points(71), points(89)],
        ..sound_rules()
    });
    let mut weak = linked(|_| {});
    weak.rules = Some(Rules {
        resistance: points(100),
        ..sound_rules()
    });
    let mut none = linked(|_| {});
    none.rules = None;

    assert_eq!(
        [refusal(falling), refusal(weak), refusal(none)],
        [
            "the rules of the world: levels must rise from above zero, fifty of them at most",
            "the rules of the world: the resistance must be past the bounds of a bar",
            "the rules of the world: links need the rules of the world",
        ]
    );
}

#[test]
fn refuses_a_curve_of_crowds_that_does_not_rise_from_one() {
    let curves = [
        vec![[2, 1], [10, 3]],
        vec![[1, 1], [10, 3], [10, 4]],
        vec![[1, 1], [10, 3], [100, 2]],
        vec![[1, 1], [10, 30]],
    ];
    let mut habit = linked(|_| {});
    habit.rules = Some(Rules {
        crowd_habit_property_id: Some(id(999)),
        ..sound_rules()
    });

    for curve in curves {
        let mut rows = linked(|_| {});
        rows.rules = Some(Rules {
            crowd_curve: curve,
            ..sound_rules()
        });
        assert_eq!(
            refusal(rows),
            "the rules of the world: crowd_curve rises from [1, 1], and no crowd weighs more \
             than its people"
        );
    }
    assert_eq!(
        refusal(habit),
        "the rules of the world: crowd_habit names a number"
    );
}

#[test]
fn refuses_a_link_it_cannot_follow() {
    let unknown = linked(|link| link.changed_property_id = id(9));
    let huge = linked(|link| link.coefficient = points(9_000_000_000_000));
    let copy = linked(|link| {
        link.replaces_copy = true;
        link.scope = Scope::Contacts;
    });

    let here = linked(|link| {
        link.here = true;
        link.scope = Scope::Contacts;
    });

    assert_eq!(
        refusal(here),
        "link `pull`: only a link from the contents, copying nothing, reads where one is"
    );
    assert!(matches!(
        Catalog::new(unknown),
        Err(CatalogError::Unknown { .. })
    ));
    assert_eq!(
        [refusal(huge), refusal(copy)],
        [
            "link `pull`: this coefficient is too large",
            "link `pull`: only a link to the same property of the contents replaces a copy",
        ]
    );
}

fn triggered(change: impl FnOnce(&mut Trigger)) -> Rows {
    let mut trigger = Trigger {
        id: id(1),
        name: "boil".to_owned(),
        conditions: vec![Condition {
            share: None,
            on: Target::Actor,
            test: Test::AtLeast {
                property: id(1),
                value: points(70),
            },
        }],
        chance: 10_000,
        cooldown: 0,
    };
    change(&mut trigger);
    Rows {
        triggers: vec![trigger],
        ..rows()
    }
}

#[test]
fn refuses_a_trigger_that_cannot_be_tested() {
    let empty = triggered(|trigger| trigger.conditions.clear());
    let lucky = triggered(|trigger| trigger.chance = 10_001);
    let crowd = triggered(|trigger| trigger.conditions[0].on = Target::Present);
    let unknown = triggered(|trigger| trigger.conditions[0].test = Test::Has { tag: id(9) });

    assert_eq!(
        [empty, lucky, crowd, unknown].map(refusal),
        [
            "trigger `boil`: it has no condition",
            "trigger `boil`: a chance cannot pass 100 %",
            "trigger `boil`: a condition is on the actor or its place",
            "trigger `boil`: a condition names something unknown",
        ]
    );
}

#[test]
fn refuses_a_profile_with_an_unknown_trigger() {
    let mut rows = rows();
    rows.profiles[1].trigger_id = Some(id(9));

    assert!(matches!(
        Catalog::new(rows),
        Err(CatalogError::Unknown { .. })
    ));
}

fn acting(action: Action) -> Rows {
    let effect = Effect {
        id: id(1),
        name: "deed".to_owned(),
        exclusive_family: None,
        strength: 0,
        duration: None,
        tag_mode: TagMode::All,
        tags: BTreeSet::new(),
        modifiers: Vec::new(),
        actions: vec![action],
        reach: Default::default(),
    };
    Rows {
        effects: vec![effect],
        ..rows()
    }
}

#[test]
fn refuses_an_action_that_names_something_unknown() {
    let deed = |deed, with_tag| {
        acting(Action {
            wears: None,
            on: Target::Actor,
            with_tag,
            deed,
        })
    };
    let rows = [
        deed(Deed::AddTag { tag: id(9) }, None),
        deed(Deed::PutEffect { effect: id(1) }, Some(id(9))),
    ];

    for rows in rows {
        assert!(matches!(
            Catalog::new(rows),
            Err(CatalogError::Unknown { .. })
        ));
    }
}

#[test]
fn refuses_an_added_profile_past_its_whole() {
    let rows = acting(Action {
        wears: None,
        on: Target::Actor,
        with_tag: None,
        deed: Deed::AddProfile {
            profile: id(2),
            degree: 101,
        },
    });

    assert_eq!(refusal(rows), "effect `deed`: a degree goes from 0 to 100");
}

#[test]
fn refuses_levels_bounds_and_years_it_cannot_follow() {
    let with = |change: fn(&mut Rules)| {
        let mut rules = sound_rules();
        change(&mut rules);
        let mut rows = linked(|_| {});
        rows.rules = Some(rules);
        refusal(rows)
    };

    let found = [
        with(|rules| rules.levels = Vec::new()),
        with(|rules| rules.levels.push(Value::from_points(95).expect("small"))),
        // One level more than the most, each with its figures.
        with(|rules| {
            rules.levels = (1..=51).filter_map(Value::from_points).collect();
            rules.reactions = vec![0; 103];
            rules.day_factors = vec![100; 103];
        }),
        with(|rules| rules.bar[1] = Value::from_thousandths(2_000_000_000)),
        with(|rules| rules.days_per_year = 0),
    ];

    assert_eq!(
        found,
        [
            "the rules of the world: levels must rise from above zero, fifty of them at most",
            "the rules of the world: reactions and day_factors take one figure for each segment of a bar",
            "the rules of the world: levels must rise from above zero, fifty of them at most",
            "the rules of the world: a bar goes from zero or less to above zero, within a million points",
            "the rules of the world: a year has a day or more",
        ]
    );
}

#[test]
fn refuses_a_pace_that_is_not_a_percentage() {
    let kept = |turn_keeps, slowest| {
        let mut rows = linked(|_| {});
        rows.rules = Some(Rules {
            turn_keeps,
            slowest,
            ..sound_rules()
        });
        refusal(rows)
    };
    let refused = "the rules of the world: a kept pace goes from 1 to 100 %";

    assert_eq!([kept(0, 1), kept(101, 1), kept(70, 0)], [refused; 3]);
}

#[test]
fn refuses_a_pace_it_cannot_follow() {
    let paced = |kind, property| {
        let mut rows = linked(|_| {});
        let of = Some(PaceOf {
            property_id: id(property),
            more: More::Faster,
        });
        rows.properties[0].kind = kind;
        rows.properties[0].pacing = Pacing {
            rise: of,
            fall: None,
        };
        refusal(rows)
    };

    assert!(paced(PropertyKind::Number, 1).ends_with("only the speed of a bar follows a property"));
    assert!(paced(PropertyKind::Bar, 999).ends_with("what changes its speed is not a property"));
}

#[test]
fn refuses_bounds_on_speeds_that_leave_out_the_usual_one() {
    let bounded = |speed_ratio| {
        let mut rows = linked(|_| {});
        rows.rules = Some(Rules {
            speed_ratio,
            ..sound_rules()
        });
        refusal(rows)
    };
    let refused = "the rules of the world: the bounds on speeds hold 100 %";

    assert_eq!(
        [bounded([0, 400]), bounded([101, 400]), bounded([25, 99])],
        [refused; 3]
    );
}

#[test]
fn lets_a_profile_give_or_take_away_a_property_of_its_type() {
    let mut rows = rows();
    rows.types[0].properties.clear();
    let mut gives = rule(Some(5), None, None);
    gives.has = Some(true);
    rows.profiles[1].values.insert(id(1), gives);

    let catalog = Catalog::new(rows).expect("a sound catalogue");

    assert!(catalog.concerns(id(2), id(1)));
    assert!(!catalog.concerns(id(1), id(1)));
}

#[test]
fn refuses_wear_rules_that_values_cannot_follow() {
    let with = |change: fn(&mut Rules)| {
        let mut rows = linked(|_| {});
        let mut rules = sound_rules();
        change(&mut rules);
        rows.rules = Some(rules);
        refusal(rows)
    };

    assert_eq!(
        [
            with(|rules| rules.most_lasting = 10_001),
            with(|rules| rules.revive = 101),
            with(|rules| rules.days_ratio = [0, 400]),
            with(|rules| rules.days_ratio = [25, 99]),
            with(|rules| rules.day_factors[2] = 0),
        ],
        [
            "the rules of the world: a push gets at most a hundred times worse",
            "the rules of the world: a woken share goes up to 100 %",
            "the rules of the world: the bounds on days hold 100 %",
            "the rules of the world: the bounds on days hold 100 %",
            "the rules of the world: a factor on days is above 0 %",
        ]
    );
}

#[test]
fn refuses_wear_it_cannot_follow() {
    let worn = |change: fn(&mut Wear)| {
        linked(|link| {
            let mut wear = Wear {
                lasting: 40,
                worsens: Default::default(),
                days: 60,
                recover_days: 180,
                days_property_id: None,
                theme: None,
            };
            change(&mut wear);
            link.wear = Some(wear);
        })
    };
    let unknown = worn(|wear| wear.days_property_id = Some((id(9), Stretch::Shorter)));

    assert!(Catalog::new(worn(|_| {})).is_ok());
    let here = linked(|link| {
        link.here = true;
        link.scope = Scope::Contacts;
    });

    assert_eq!(
        refusal(here),
        "link `pull`: only a link from the contents, copying nothing, reads where one is"
    );
    assert!(matches!(
        Catalog::new(unknown),
        Err(CatalogError::Unknown { .. })
    ));
    assert_eq!(
        [
            worn(|wear| wear.days = 0),
            worn(|wear| wear.recover_days = 0),
            worn(|wear| wear.lasting = 301),
            worn(|wear| wear.theme = Some(String::new())),
        ]
        .map(refusal),
        [
            "link `pull`: getting used to a push and forgetting it take a day or more",
            "link `pull`: getting used to a push and forgetting it take a day or more",
            "link `pull`: it gets worse than the rules of the world allow",
            "link `pull`: a theme has a name",
        ]
    );
}

type Spoil = fn(&mut u16, &mut u8, &mut Value, &mut Option<(Id<Property>, Sway)>);

// One trigger on the piety, at a risk the change then spoils.
fn risky(change: impl FnOnce(&mut Test)) -> Rows {
    let mut test = Test::Risk {
        property: id(1),
        from: points(50),
        to: points(100),
        most: 5_000,
        curve: 2,
        with: None,
    };
    change(&mut test);
    let mut rows = rows();
    rows.triggers.push(Trigger {
        id: id(1),
        name: "brim".to_owned(),
        conditions: vec![Condition {
            share: None,
            on: Target::Actor,
            test,
        }],
        chance: 10_000,
        cooldown: 0,
    });
    rows
}

#[test]
fn refuses_a_risk_it_cannot_follow() {
    let spoilt = |change: Spoil| {
        risky(|test| {
            if let Test::Risk {
                to,
                most,
                curve,
                with,
                ..
            } = test
            {
                change(most, curve, to, with);
            }
        })
    };
    let out_of_shape = "a risk goes from one value to another, up to 100 %, on a curve of 1 to 3";

    assert!(Catalog::new(risky(|_| {})).is_ok());
    assert_eq!(
        [
            spoilt(|_, _, to, _| *to = points(50)),
            spoilt(|most, _, _, _| *most = 10_001),
            spoilt(|_, curve, _, _| *curve = 0),
            spoilt(|_, curve, _, _| *curve = 4),
        ]
        .map(refusal),
        [out_of_shape; 4].map(|reason| format!("trigger `brim`: {reason}"))
    );
    assert_eq!(
        refusal(spoilt(|_, _, _, with| *with = Some((id(1), Sway::Less)))),
        "trigger `brim`: a risk is swayed by a number"
    );
}

#[test]
fn refuses_bounds_on_a_risk_that_do_not_hold_the_whole_of_it() {
    let with = |ratio| {
        let mut rows = rows();
        rows.rules = Some(Rules {
            risk_ratio: ratio,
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
            ..sound_rules()
        });
        refusal(rows)
    };

    assert_eq!(
        [[0, 400], [101, 400], [25, 99]].map(with),
        ["the rules of the world: the bounds on a risk hold 100 %"; 3]
    );
}

#[test]
fn refuses_to_keep_facts_for_no_time() {
    let mut rows = rows();
    rows.rules = Some(Rules {
        fact_years: 0,
        ..sound_rules()
    });

    assert_eq!(
        refusal(rows),
        "the rules of the world: facts are kept for a year or more"
    );
}

#[test]
fn refuses_a_fact_of_a_group_over_no_days() {
    let mut rows = rows();
    rows.rules = Some(Rules {
        tally_days: 0,
        ..sound_rules()
    });

    assert_eq!(
        refusal(rows),
        "the rules of the world: a fact of a group covers a day or more"
    );
}

#[test]
fn refuses_a_share_that_is_not_of_a_value_of_the_actor() {
    let with = |share: u8, on: Target| {
        let mut rows = risky(|_| {});
        rows.triggers[0].conditions[0].share = Some(share);
        rows.triggers[0].conditions[0].on = on;
        Catalog::new(rows).is_ok()
    };

    assert!(with(100, Target::Actor));
    for (share, on) in [
        (0, Target::Actor),
        (101, Target::Actor),
        (50, Target::Place),
    ] {
        assert!(!with(share, on), "{share} on {on:?}");
    }
}

#[test]
fn refuses_an_effect_kept_in_no_packet() {
    let mut rows = rows();
    rows.rules = Some(Rules {
        most_strikes: 24,
        effect_packets: 0,
        sorting_days: Rules::default_sorting_days(),
        split_share: Rules::default_split_share(),
        split_segment: Rules::default_split_segment(),
        groups_per_place: Rules::default_groups_per_place(),
        merge_gap: Rules::default_merge_gap(),
        crowd_curve: Rules::default_crowd_curve(),
        crowd_habit_property_id: None,
        ..sound_rules()
    });

    assert_eq!(
        refusal(rows),
        "the rules of the world: an effect held in part is kept in a packet or more"
    );
}
