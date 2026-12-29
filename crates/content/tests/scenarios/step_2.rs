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

    let up = world.days_until(|world| world.number("ana", "anger") >= 50.0);
    world.pass_days(59 - up);
    // The war drums stop after 60 days: then it comes back.
    let from = world.number("ana", "anger");
    let down = world.days_until(|world| world.number("ana", "anger") <= from - 40.0);

    // Coming back is not slowed by the distance from zero.
    assert_eq!((up, down), (32, 25));
}

#[test]
fn calms_one_who_moves_away_from_the_garrison() {
    let mut world = World::new(GARRISON);
    world.put("district", "war drums");
    assert_eq!(world.days_of(2, "ana", "anger"), ["0.8", "1.563"]);

    world.move_home("ana", "quiet district");

    assert_eq!(world.days_of(2, "ana", "anger"), ["1.501", "1.441"]);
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

    // A share of the way left each day: a few months to be there.
    world.pass_days(59);
    world.put("district", "war drums");
    world.pass_days(59);

    let angers = ["lover", "indifferent", "hater"].map(|who| world.read(who, "anger"));
    assert_eq!(angers, ["29.389", "0", "-29.389"]);
}

// Coming back to zero is about as hard as leaving it.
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

    let up = world.days_until(|world| world.number("ana", "karma") <= -60.0);
    world.pass_days(59 - up);
    let from = world.number("ana", "karma");
    let down = world.days_until(|world| world.number("ana", "karma") >= from + 60.0);

    assert_eq!((up, down), (50, 90));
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
    assert_eq!(world.days_of(2, "bo", "anger"), ["31.16", "2.263"]);
    // The garrison alone would stop at 20: the neighbour adds its 9.
    world.pass_days(55);
    assert_eq!(world.read("bo", "anger"), "25.099");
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
    swing(&mut world, 1_000);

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

    // The war drums are beaten again and again, for years.
    for _ in 0..20 {
        world.put("district", "war drums");
        world.pass_days(59);
    }
    assert_eq!(world.read("ana", "anger"), "100");

    world.pass_days(600);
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
    // Long enough without moving to be calm again: the last of the way back is walked in
    // very small steps, and the calm days only start once it has arrived.
    world.pass_days(500);
    world.move_home("ana", "district");
    world.put("district", "war drums");

    let after_the_wars = world.days_until(|world| world.number("ana", "anger") >= 50.0);

    // The full pace, as the very first time.
    let mut fresh = World::new(&text);
    fresh.put("district", "war drums");
    let first_time = fresh.days_until(|world| world.number("ana", "anger") >= 50.0);
    assert_eq!(after_the_wars, first_time);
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
    world.pass_days(50);
    assert!((world.number("ana", "anger") - 20.0).abs() < 1.0);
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
            "coefficient = 25\ndays = 30\nlasting = 250\nworsens = \"both\"\n",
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
                coefficient = 50\nscope = \"container\"\ndays = 90\nlasting = 200\nworsens = \"both\"\n";
    let mut world = World::new(&format!("{town}{ring}"));
    let early = swing(&mut world, 100);
    swing(&mut world, 3_000);

    let late = swing(&mut world, 200);

    assert!(late < early / 2.0, "early {early}, late {late}");
}

#[test]
fn reacts_in_five_levels_and_on_a_wider_bar_when_the_files_say_so() {
    let five = |text: &str| {
        let mut world = World::with_rules(
            text,
            &[
                (
                    "levels = [16, 46, 71, 89]",
                    "levels = [16, 40, 46, 71, 89]\nbar = [-150, 150]",
                ),
                ("resistance = 125", "resistance = 200"),
                (
                    "reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]",
                    "reactions = [-250, -200, -150, -100, -50, 0, 50, 100, 150, 200, 250]\n\
                     day_factors = [25, 40, 50, 67, 80, 100, 125, 150, 200, 300, 400]",
                ),
            ],
        );
        world.put("district", "war drums");
        let pushes = world.pushes_on("ana", "anger");
        pushes
            .into_iter()
            .map(|(link, amount)| (link.to_owned(), amount))
            .collect::<Vec<_>>()
    };

    // Five times 5 at the top level, felt at one fifth more by ana: with four levels it was 20.
    assert_eq!(five(GARRISON), [("garrison".to_owned(), "30".into())]);
}
