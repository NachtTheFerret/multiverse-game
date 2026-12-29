//! Step 2: effects, links and values that move day after day.

use crate::world::World;

// Militarism of where one lives angers, more or less according to one's taste for it.
const GARRISON: &str = r#"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
sensitivity = "taste"
coefficient = 5
scope = "contents"

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "quiet district"
profile = "place"

[[entity]]
name = "ana"
profile = "person"
home = "district"
"#;

#[test]
fn lets_anger_rise_slowly_and_fall_faster() {
    let text = GARRISON.replace("coefficient = 5", "coefficient = 20");
    let mut world = World::new(&text);
    world.put("district", "war drums");

    let mut up = 0;
    while world.number("ana", "anger") < 80.0 {
        world.pass_a_day();
        up += 1;
    }
    world.pass_days(59 - up);
    let mut down = 0;
    while world.number("ana", "anger") > 0.0 {
        world.pass_a_day();
        down += 1;
    }

    // Coming back takes the full pace, 4 a day.
    assert_eq!((up, down), (32, 20));
}

#[test]
fn calms_one_who_moves_away_from_the_garrison() {
    let mut world = World::new(GARRISON);
    world.put("district", "war drums");
    assert_eq!(world.days_of(2, "ana", "anger"), ["4", "7.872"]);

    world.move_home("ana", "quiet district");

    assert_eq!(world.days_of(2, "ana", "anger"), ["3.872", "0"]);
}

#[test]
fn moves_lovers_and_haters_of_war_opposite_ways_and_leaves_the_indifferent() {
    let others = r#"
[[entity]]
name = "lover"
profile = "person"
home = "district"
values = { taste = 80 }

[[entity]]
name = "indifferent"
profile = "person"
home = "district"
values = { taste = 0 }

[[entity]]
name = "hater"
profile = "person"
home = "district"
values = { taste = -80 }
"#;
    let mut world = World::new(&format!("{GARRISON}{others}"));
    world.put("district", "war drums");

    world.pass_days(40);

    let angers = ["lover", "indifferent", "hater"].map(|who| world.read(who, "anger"));
    assert_eq!(angers, ["30", "0", "-30"]);
}

// Coming back to zero is as hard as leaving it. The one day of difference comes from the pace of
// a day being set by where the value starts it.
#[test]
fn clears_karma_about_as_slowly_as_it_stained_it() {
    let horror = r#"
[[link]]
name = "atrocities"
from = "horror"
to = "karma"
coefficient = 20
scope = "contents"

[[effect]]
name = "long massacre"
days = 60
add = { horror = -90 }
"#;
    let mut world = World::new(&format!("{GARRISON}{horror}"));
    world.put("district", "long massacre");

    let mut up = 0;
    while world.number("ana", "karma") > -80.0 {
        world.pass_a_day();
        up += 1;
    }
    world.pass_days(59 - up);
    assert_eq!(world.read("ana", "karma"), "-80");
    let mut down = 0;
    while world.number("ana", "karma") < 0.0 {
        world.pass_a_day();
        down += 1;
    }

    assert_eq!((up, down), (32, 33));
}

const NEIGHBOURS: &str = r#"
[[link]]
name = "neighbours"
from = "anger"
to = "anger"
coefficient = 3
scope = "contacts"

[[entity]]
name = "brute"
profile = "person"
location = "quiet district"
values = { anger = 80 }

[[entity]]
name = "bo"
profile = "person"
home = "district"
location = "quiet district"
"#;

#[test]
fn adds_up_the_garrison_an_angry_neighbour_and_drink() {
    let mut world = World::new(&format!("{GARRISON}{NEIGHBOURS}"));
    world.put("district", "war drums");
    world.put("bo", "drunk");

    assert_eq!(
        world.pushes_on("bo", "anger"),
        [("garrison", "20".into()), ("neighbours", "9".into())]
    );
    // Drink counts at once and leaves with its two days; it is never stored.
    assert_eq!(world.days_of(2, "bo", "anger"), ["34", "7.872"]);
    // The garrison alone would stop at 20: the neighbour adds its 9.
    world.pass_days(20);
    assert_eq!(world.read("bo", "anger"), "29");
}

#[test]
fn averages_two_neighbours_of_one_link_and_names_both() {
    let grumbler = r#"
[[entity]]
name = "grumbler"
profile = "person"
location = "quiet district"
values = { anger = 20 }
"#;
    let world = World::new(&format!("{GARRISON}{NEIGHBOURS}{grumbler}"));

    // Levels 3 and 1 make 2, three points each.
    assert_eq!(
        world.pushes_on("bo", "anger"),
        [("garrison", "0".into()), ("neighbours", "6".into())]
    );
    assert_eq!(
        world.sources_of("bo", "anger", "neighbours"),
        ["brute", "grumbler"]
    );
}

#[test]
fn lets_the_strongest_fate_win_until_it_ends() {
    let mut world = World::new(GARRISON);
    world.put("ana", "blessing");
    assert_eq!(world.read("ana", "vigour"), "15");

    world.put("ana", "death curse");
    assert_eq!(world.read("ana", "vigour"), "5");

    world.pass_days(2);
    assert_eq!(world.read("ana", "vigour"), "15");
}

#[test]
fn gives_the_blessing_back_to_who_washes_the_curse_away() {
    let mut world = World::new(GARRISON);
    world.put("ana", "blessing");
    world.put("ana", "death curse");

    world.put("ana", "holy water");

    assert_eq!(world.read("ana", "vigour"), "15");
}

#[test]
fn drops_two_wards_that_cancel_each_other_in_any_order() {
    for wards in [["sun ward", "moon ward"], ["moon ward", "sun ward"]] {
        let mut world = World::new(GARRISON);
        for ward in wards {
            world.put("ana", ward);
        }

        assert_eq!(world.read("ana", "vigour"), "10");
    }
}

#[test]
fn counts_once_the_blood_received_twice() {
    let mut world = World::new(GARRISON);
    world.gain("ana", "vampire").expect("accepted");

    world.put("ana", "night blood");

    assert_eq!(world.read("ana", "vigour"), "15");
    let effects = world.region.effects(&world.catalog, world.id("ana"));
    assert_eq!(effects.expect("known")[0].sources.len(), 2);
}

#[test]
fn never_takes_a_number_below_zero_and_gives_it_back() {
    let mut world = World::new(GARRISON);

    world.put("ana", "plague");
    assert_eq!(world.read("ana", "vigour"), "0");

    world.pass_days(2);
    assert_eq!(world.read("ana", "vigour"), "10");
}

fn crowd(coefficient: i64) -> String {
    let mut text = format!(
        r#"
[[link]]
name = "people make the district"
from = "anger"
to = "anger"
coefficient = 100
scope = "container"

[[link]]
name = "district makes people"
from = "anger"
to = "anger"
coefficient = {coefficient}
scope = "contents"

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "first"
profile = "person"
home = "district"
values = {{ anger = 80 }}
"#
    );
    for number in 0..9 {
        text += &format!(
            "[[entity]]\nname = \"other {number}\"\nprofile = \"person\"\nhome = \"district\"\n"
        );
    }
    text
}

// The anger of the district, day after day.
fn swing(world: &mut World, days: u32) -> f64 {
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for _ in 0..days {
        world.pass_a_day();
        let now = world.number("district", "anger");
        low = low.min(now);
        high = high.max(now);
        for who in ["district", "first", "other 0"] {
            assert!((-100.0..=100.0).contains(&world.number(who, "anger")));
        }
    }
    high - low
}

#[test]
fn settles_a_crowd_and_its_district_that_feed_each_other() {
    let mut world = World::new(&crowd(25));
    swing(&mut world, 300);

    assert_eq!(swing(&mut world, 50), 0.0);
    // The district does push back: one who started calm is not any more.
    assert!(world.number("other 0", "anger") > 0.0);
}

#[test]
fn damps_a_district_that_turns_its_people_against_its_mood() {
    let mut world = World::new(&crowd(-25));
    let early = swing(&mut world, 100);
    swing(&mut world, 200);

    let late = swing(&mut world, 100);

    assert!(late < early / 2.0, "early {early}, late {late}");
}

#[test]
fn stops_at_the_end_of_the_bar_when_everything_goes_wrong_then_recovers() {
    let lovers = GARRISON.replace(
        "home = \"district\"",
        "home = \"district\"\nvalues = { taste = 100, anger = 0 }",
    );
    let text = lovers.replace("coefficient = 5", "coefficient = 50");
    let mut world = World::new(&text);
    world.put("district", "war drums");

    world.pass_days(59);
    assert_eq!(world.read("ana", "anger"), "100");

    world.pass_days(60);
    assert_eq!(world.read("ana", "anger"), "0");
}

#[test]
fn damps_a_loop_that_goes_through_a_town() {
    let town = crowd(-25)
        .replace("name = \"district\"\nprofile = \"place\"\n", "name = \"district\"\nprofile = \"place\"\nhome = \"town\"\n\n[[entity]]\nname = \"town\"\nprofile = \"place\"\n")
        .replace("name = \"district makes people\"", "name = \"district makes people\"\n# The town hears its district, which hears the town.");
    let ring = "[[link]]\nname = \"district to town\"\nfrom = \"anger\"\nto = \"anger\"\n\
                coefficient = 50\nscope = \"container\"\n";
    let mut world = World::new(&format!("{town}{ring}"));
    let early = swing(&mut world, 100);
    swing(&mut world, 900);

    let late = swing(&mut world, 100);

    assert!(late < early / 2.0, "early {early}, late {late}");
}

#[test]
fn stays_sensitive_after_a_war_that_stops_and_starts_again() {
    let text = GARRISON.replace("coefficient = 5", "coefficient = 20");
    let mut world = World::new(&text);
    world.put("district", "war drums");
    // The war comes and goes under one's feet, three times in a row.
    for _ in 0..3 {
        world.pass_days(30);
        world.move_home("ana", "quiet district");
        world.pass_days(30);
        world.move_home("ana", "district");
        world.put("district", "war drums");
    }
    world.move_home("ana", "quiet district");
    // Long enough without moving to be calm again.
    world.pass_days(150);
    world.move_home("ana", "district");
    world.put("district", "war drums");

    let mut days = 0;
    while world.number("ana", "anger") < 80.0 {
        world.pass_a_day();
        days += 1;
    }

    // The full pace, as the very first time.
    assert_eq!(days, 32);
}

#[test]
fn keeps_a_moving_value_where_it_is_and_walks_it_to_the_new_target() {
    let text = GARRISON.replace("coefficient = 5", "coefficient = 20");
    let mut world = World::new(&text);
    world.put("district", "war drums");
    world.pass_days(10);
    let before = world.number("ana", "anger");

    // The settings change under the living world: a link four times weaker.
    world.catalog = World::new(GARRISON).catalog;

    assert_eq!(world.number("ana", "anger"), before);
    world.pass_days(20);
    assert_eq!(world.read("ana", "anger"), "20");
}

#[test]
fn still_settles_a_crowd_whose_pushes_wear_and_worsen() {
    let worn = crowd(25)
        .replace(
            "coefficient = 100\n",
            "coefficient = 100\ndays = 60\nlasting = 40\n",
        )
        .replace(
            "coefficient = 25\n",
            "coefficient = 25\ndays = 30\nlasting = 250\n",
        );
    let mut world = World::new(&worn);
    swing(&mut world, 2_000);

    let late = swing(&mut world, 200);

    assert!(late < 1.0, "{late}");
}

#[test]
fn still_damps_a_loop_through_a_town_when_it_wears() {
    let town = crowd(-25)
        .replace("name = \"district\"\nprofile = \"place\"\n", "name = \"district\"\nprofile = \"place\"\nhome = \"town\"\n\n[[entity]]\nname = \"town\"\nprofile = \"place\"\n")
        .replace("coefficient = -25\n", "coefficient = -25\ndays = 30\nlasting = 40\n");
    let ring = "[[link]]\nname = \"district to town\"\nfrom = \"anger\"\nto = \"anger\"\n\
                coefficient = 50\nscope = \"container\"\ndays = 90\nlasting = 200\n";
    let mut world = World::new(&format!("{town}{ring}"));
    let early = swing(&mut world, 100);
    swing(&mut world, 3_000);

    let late = swing(&mut world, 200);

    assert!(late < early / 2.0, "early {early}, late {late}");
}
