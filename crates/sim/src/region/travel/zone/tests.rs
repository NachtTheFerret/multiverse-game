use super::*;

// There from the 100th second, 10 seconds every 50.
fn storm(every: Option<u64>) -> Zone {
    Zone {
        inner: 0,
        outer: 1,
        pace: 0,
        danger: 0,
        effect_id: None,
        eased_by: None,
        rock: 0,
        crush_id: None,
        damage: 0,
        starts: GameTime::from_seconds(100),
        lasts: Some(10),
        every,
    }
}

fn during(zone: Zone, from: u64, to: u64) -> bool {
    zone.is_there_during(GameTime::from_seconds(from), GameTime::from_seconds(to))
}

#[test]
fn sees_a_storm_shorter_than_the_time_looked_at() {
    assert!(during(storm(None), 50, 200));
    assert!(during(storm(Some(50)), 120, 180));
}

#[test]
fn sees_no_storm_between_two_of_them_or_after_the_only_one() {
    assert!(!during(storm(None), 50, 99));
    assert!(!during(storm(None), 120, 500));
    assert!(!during(storm(Some(50)), 110, 149));
}
