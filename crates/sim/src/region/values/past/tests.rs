use std::collections::BTreeMap;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::Rules;
use crate::id::RegionId;
use crate::region::entity::Fact;
use crate::value::Value;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

// Years of one day, and one of them kept.
fn catalog() -> Catalog {
    let points = |points| Value::from_points(points).expect("small");
    let rules = Rules {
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
        days_per_year: 1,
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
        fact_years: 1,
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
    };
    let rows = Rows {
        rules: Some(rules),
        ..Rows::default()
    };
    Catalog::new(rows).expect("sound")
}

#[test]
fn keeps_the_fact_behind_an_act_on_its_way() {
    let now = GameTime::from_seconds(SECONDS_PER_DAY * 5);
    let mut region = Region::new(RegionId::default(), GameTime::START);
    region.facts = BTreeMap::from([1, 2].map(|number| {
        let fact = Fact {
            members: None,
            id: id(number),
            act_profile_id: id(1),
            actor_id: id(1),
            place_id: None,
            at: GameTime::START,
            cause_id: None,
            aim: None,
        };
        (fact.id, fact)
    }));
    region.pending = [(id(1), id(1), Some(id(2)), None)].into();

    region.forget(&catalog(), now);

    let kept: Vec<_> = region.facts().map(|fact| fact.id).collect();
    assert_eq!(kept, [id(2)]);
    assert_eq!(region.totals().map(|total| total.times).sum::<u64>(), 1);
}

#[test]
fn counts_each_member_of_a_group_who_did_it() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let fact = Fact {
        members: Some(150),
        id: id(1),
        act_profile_id: id(1),
        actor_id: id(1),
        place_id: None,
        at: GameTime::START,
        cause_id: None,
        aim: None,
    };
    region.facts = BTreeMap::from([(fact.id, fact)]);

    region.forget(&catalog(), GameTime::from_seconds(SECONDS_PER_DAY * 5));

    assert_eq!(region.totals().map(|total| total.times).sum::<u64>(), 150);
}
