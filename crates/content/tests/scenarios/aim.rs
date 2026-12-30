//! Who a crisis is aimed at: whoever or whatever outside the person pushes the hardest.

use crate::world::World;

const ANGER: &str = r#"
[[effect]]
name = "spent"
family = "spent"
actions = [{ change = "anger", by = -50 }]

[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "act"
type = "act"

[[profile]]
name = "outburst"
type = "act"
parent = "act"
trigger = "brim"
effects = ["spent"]
aims = true

[[trigger]]
name = "brim"
when = [{ property = "anger", at_least = 15 }]
wait_days = 1000

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "ana"
profile = "person"
home = "district"
location = "district"
"#;

// Whom Ana's first outburst names, in a world with these rows as well.
fn aimed(rows: &str) -> Option<String> {
    let mut world = World::new(&format!("{ANGER}{rows}"));
    world.pass_days(60);
    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);
    let aim = fact.expect("an outburst").aim?;
    let named = ["district", "ana", "bob", "cy"]
        .into_iter()
        .filter(|name| !["bob", "cy"].contains(name) || rows.contains(&format!("\"{name}\"")))
        .find(|&name| world.id(name) == aim.entity_id);
    Some(named.expect("a known entity").to_owned())
}

fn link(from: &str, scope: &str, coefficient: i64) -> String {
    format!(
        "[[link]]\nname = \"{from} {scope}\"\nfrom = \"{from}\"\nto = \"anger\"\ncoefficient = {coefficient}\nscope = \"{scope}\"\n"
    )
}

fn person(name: &str, values: &str) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"person\"\nlocation = \"district\"\nvalues = {{ {values} }}\n"
    )
}

fn militarist_district(rows: &str) -> String {
    let file = ANGER.replace(
        "profile = \"place\"",
        "profile = \"place\"\nvalues = { militarism = 90 }",
    );
    format!("{file}{rows}")
}

#[test]
fn names_the_place_that_pushes() {
    let mut world = World::new(&militarist_district(&link("militarism", "contents", 10)));
    world.pass_days(60);

    let fact = world.region.facts().next().expect("an outburst");

    assert_eq!(
        fact.aim.map(|aim| aim.entity_id),
        Some(world.id("district"))
    );
}

#[test]
fn names_the_neighbour_who_pushes_the_most_among_those_averaged() {
    let rows = [
        link("piety", "contacts", 10),
        person("bob", "piety = 30"),
        person("cy", "piety = 90"),
    ]
    .concat();

    assert_eq!(aimed(&rows).as_deref(), Some("cy"));
}

#[test]
fn names_nobody_when_only_the_person_pushes() {
    let rows = link("piety", "self", 30).replace("name = \"piety self\"", "name = \"own\"");
    let devout = ANGER.replace(
        "location = \"district\"\n",
        "location = \"district\"\nvalues = { piety = 90 }\n",
    );
    let mut world = World::new(&format!("{devout}{rows}"));
    world.pass_days(60);

    let fact = world.region.facts().next().expect("an outburst");

    assert_eq!(fact.aim, None);
}

// Bob acts on the district once; then whom Ana's outburst names.
fn after_bob(change: &str) -> (Option<String>, World) {
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "vigour = 50"),
        format!(
            "[[effect]]\nname = \"agitate\"\nactions = [{{ on = \"place\", change = \"militarism\", {change} }}]\n\
             [[profile]]\nname = \"agitation\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"agitate\"]\n\
             [[trigger]]\nname = \"keen\"\nwhen = [{{ property = \"vigour\", at_least = 40 }}]\nwait_days = 1000\n"
        ),
    ]
    .concat();
    let mut world =
        World::new(&militarist_district(&rows).replacen("militarism = 90", "militarism = 70", 1));
    world.pass_days(60);
    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);
    let aim = fact.expect("an outburst").aim.expect("a target");
    let named = ["district", "bob"]
        .into_iter()
        .find(|&name| world.id(name) == aim.entity_id);
    (named.map(str::to_owned), world)
}

#[test]
fn names_whoever_made_the_place_push() {
    let (named, _) = after_bob("by = 20, lasting = true");

    assert_eq!(named.as_deref(), Some("bob"));
}

#[test]
fn leaves_the_place_named_when_the_last_to_touch_it_calmed_it_or_only_for_a_while() {
    for change in [
        "by = -20, lasting = true",
        "by = 20",
        "by = 10, lasting = true",
    ] {
        let (named, _) = after_bob(change);

        assert_eq!(named.as_deref(), Some("district"), "{change}");
    }
}

#[test]
fn names_what_pushes_a_value_down_to_a_low_bound_with_the_link_it_used() {
    let rows = link("militarism", "contents", -10);
    let low = militarist_district(&rows).replace("at_least = 15", "at_most = -15");
    let mut world = World::new(&low);
    world.pass_days(60);

    let aim = world.region.facts().next().expect("an outburst").aim;

    let aim = aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("district"));
    let used = world.catalog.links().next().expect("one link").id;
    assert_eq!(aim.link_id, used);
}

#[test]
fn names_the_place_for_an_anger_of_its_own_that_sets_one_off() {
    let rows = link("militarism", "self", 10);
    let of_place = militarist_district(&rows).replace(
        "{ property = \"anger\", at_least = 15 }",
        "{ on = \"place\", property = \"anger\", at_least = 15 }",
    );
    let mut world = World::new(&of_place);
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("district"));
}

#[test]
fn takes_the_first_link_and_the_first_neighbour_at_the_same_strength() {
    let twice = [
        link("piety", "contacts", 10),
        link("piety", "contacts", 10).replace("name = \"piety contacts\"", "name = \"again\""),
        person("bob", "piety = 60"),
        person("cy", "piety = 60"),
    ]
    .concat();
    let mut world = World::new(&format!("{ANGER}{twice}"));
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("bob"));
    let first = world.catalog.links().next().expect("a link").id;
    assert_eq!(aim.link_id, first);
}

#[test]
fn keeps_the_whole_past_when_an_act_cannot_do_what_it_says() {
    // Nobody has a militarism of their own: the second outburst and the first can do nothing.
    let rows = militarist_district(&link("militarism", "contents", 10))
        .replace("wait_days = 1000", "wait_days = 5")
        .replace(
            "change = \"anger\", by = -50",
            "change = \"militarism\", by = -50",
        );
    let mut world = World::new(&rows);

    world.pass_days(60);

    assert!(world.region.facts().count() > 5);
}

#[test]
fn does_not_count_what_an_act_did_to_its_own_author_as_done_to_the_place() {
    // Bob leaves an effect on the district, which is noted as what last moved its piety, and
    // raises his own: nothing he did moved the piety of the place for good.
    let rows = [
        link("piety", "contents", 10),
        person("bob", "vigour = 50"),
        "[[effect]]\nname = \"shrine\"\nadd = { piety = -10 }\n\
         [[effect]]\nname = \"pray\"\nactions = [{ on = \"place\", put_effect = \"shrine\" }, \
         { change = \"piety\", by = 10, lasting = true }]\n\
         [[profile]]\nname = \"prayer\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"pray\"]\n\
         [[trigger]]\nname = \"keen\"\nwhen = [{ property = \"vigour\", at_least = 40 }]\nwait_days = 1000\n"
            .to_owned(),
    ]
    .concat();
    let devout = ANGER.replace(
        "profile = \"place\"",
        "profile = \"place\"\nvalues = { piety = 90 }",
    );
    let mut world = World::new(&format!("{devout}{rows}"));
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("district"));
}

#[test]
fn aims_at_nobody_when_the_act_is_not_one_that_aims() {
    let rows =
        militarist_district(&link("militarism", "contents", 10)).replace("aims = true\n", "");
    let mut world = World::new(&rows);
    world.pass_days(60);

    let fact = world.region.facts().next().expect("an outburst");

    assert_eq!(fact.aim, None);
}

#[test]
fn stops_blaming_the_author_once_their_days_are_over() {
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "vigour = 50"),
        "[[effect]]\nname = \"agitate\"\nactions = [{ on = \"place\", change = \"militarism\", by = 90, lasting = true }]\n\
         [[profile]]\nname = \"agitation\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"agitate\"]\n\
         [[trigger]]\nname = \"keen\"\nwhen = [{ property = \"vigour\", at_least = 40 }]\nwait_days = 1000\n"
            .to_owned(),
    ]
    .concat();
    let text = format!("{ANGER}{rows}");
    let changes = [("resistance = 125", "resistance = 125\nauthor_days = 1")];
    let mut world = World::with_rules(&text, &changes);
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("district"));
}

// Bob acts first, then Cid once two days later; then whom Ana's outburst names.
fn after_bob_then_cid(change: &str) -> &'static str {
    let cid = format!("change = \"militarism\", {change}");
    after_two("change = \"militarism\", by = 20, lasting = true", &cid, "")
}

// The same with what each does to the district, and these rows as well.
fn after_two(bob: &str, cid: &str, more: &str) -> &'static str {
    let act = |who: &str, piety: &str, done: &str| {
        format!(
            "[[effect]]\nname = \"{who} acts\"\nactions = [{{ on = \"place\", {done} }}]\n\
             [[profile]]\nname = \"{who} at it\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"{who}\"\neffects = [\"{who} acts\"]\n\
             [[trigger]]\nname = \"{who}\"\nwhen = [{{ property = \"taste\", {piety} }}]\nwait_days = 1000\n"
        )
    };
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "taste = 50"),
        // Cid's taste is pulled down by a link, so that theirs comes after.
        person("cid", "taste = 0, karma = 40"),
        "[[link]]\nname = \"wait\"\nfrom = \"karma\"\nto = \"taste\"\ncoefficient = -20\nscope = \"self\"\n"
            .to_owned(),
        act("bob", "at_least = 40", bob),
        act("cid", "at_most = -5", cid),
        more.to_owned(),
    ]
    .concat();
    let text = militarist_district(&rows)
        .replacen("militarism = 90", "militarism = 50", 1)
        // Ana takes no part: two doing the same act would share its weight.
        .replacen(
            "location = \"district\"\n",
            "location = \"district\"\nvalues = { taste = 0 }\n",
            1,
        )
        // Ana breaks again and again: the last time comes after both.
        .replacen("wait_days = 1000", "wait_days = 5", 1);
    let mut world = World::new(&text);
    world.pass_days(60);
    let cid = world.id("cid");
    assert!(world.region.facts().any(|fact| fact.actor_id == cid));
    let ana = world.id("ana");
    let fact = world
        .region
        .facts()
        .filter(|fact| fact.actor_id == ana)
        .last();
    let aim = fact.expect("an outburst").aim.expect("a target");
    ["district", "bob", "cid"]
        .into_iter()
        .find(|&name| world.id(name) == aim.entity_id)
        .expect("one of them")
}

#[test]
fn keeps_the_author_of_a_large_move_past_a_small_one() {
    for change in [
        "by = 1, lasting = true",
        "by = -1, lasting = true",
        "by = -20",
    ] {
        assert_eq!(after_bob_then_cid(change), "bob", "{change}");
    }
}

#[test]
fn replaces_the_author_with_that_of_a_later_large_move() {
    assert_eq!(after_bob_then_cid("by = 20, lasting = true"), "cid");
    assert_eq!(after_bob_then_cid("by = -20, lasting = true"), "district");
}

#[test]
fn counts_what_really_moved_not_what_the_act_says() {
    // The place is already at the top: asking for 20 more moves nothing.
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "vigour = 50"),
        "[[effect]]\nname = \"agitate\"\nactions = [{ on = \"place\", change = \"militarism\", by = 20, lasting = true }]\n\
         [[profile]]\nname = \"agitation\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"agitate\"]\n\
         [[trigger]]\nname = \"keen\"\nwhen = [{ property = \"vigour\", at_least = 40 }]\nwait_days = 1000\n"
            .to_owned(),
    ]
    .concat();
    let full = militarist_district(&rows).replacen("militarism = 90", "militarism = 100", 1);
    let mut world = World::new(&full);
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("district"));
}

// Bob acts once, leaving on the district an effect of these fields, after what else is written;
// then whom Ana's last outburst names.
fn after_bob_puts(effect: &str, militarism: i64) -> &'static str {
    after_bob_puts_on(effect, &format!("militarism = {militarism} }}"))
}

// The same on a district that a ban already holds.
fn after_bob_puts_under_a_ban(effect: &str, militarism: i64) -> &'static str {
    let district = format!("militarism = {militarism} }}\neffects = [\"ban\"]");
    after_bob_puts_on(effect, &district)
}

// Bob puts the effect on a district whose values end so.
fn after_bob_puts_on(effect: &str, district: &str) -> &'static str {
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "vigour = 50"),
        format!(
            "[[effect]]\nname = \"garrison\"\n{effect}\n\
             [[effect]]\nname = \"order\"\nactions = [{{ on = \"place\", put_effect = \"garrison\" }}]\n\
             [[profile]]\nname = \"levy\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"order\"]\n\
             [[trigger]]\nname = \"keen\"\nwhen = [{{ property = \"vigour\", at_least = 40 }}]\nwait_days = 1000\n"
        ),
    ]
    .concat();
    let text = militarist_district(&rows)
        .replacen("militarism = 90 }", district, 1)
        // Ana breaks again and again, so that the last time comes long after Bob acted.
        .replacen("wait_days = 1000", "wait_days = 5", 1);
    let mut world = World::new(&text);
    world.pass_days(60);
    let ana = world.id("ana");
    let fact = world
        .region
        .facts()
        .filter(|fact| fact.actor_id == ana)
        .last();
    let aim = fact.expect("an outburst").aim.expect("a target");
    ["district", "bob"]
        .into_iter()
        .find(|&name| world.id(name) == aim.entity_id)
        .expect("one of them")
}

#[test]
fn names_whoever_put_an_effect_on_the_place_while_it_lasts() {
    assert_eq!(after_bob_puts("add = { militarism = 20 }", 70), "bob");
}

#[test]
fn leaves_the_place_named_once_the_effect_is_over_or_when_it_calms_the_place() {
    for effect in [
        "days = 2\nadd = { militarism = 20 }",
        "add = { militarism = -10 }",
    ] {
        assert_eq!(after_bob_puts(effect, 70), "district", "{effect}");
    }
}

#[test]
fn names_the_later_of_who_put_an_effect_and_who_moved_the_value() {
    let garrison = "[[effect]]\nname = \"garrison\"\nadd = { militarism = 20 }\n";
    let put = "put_effect = \"garrison\"";
    let moved = "change = \"militarism\", by = 20, lasting = true";

    assert_eq!(after_two(moved, put, garrison), "cid");
    assert_eq!(after_two(put, moved, garrison), "cid");
}

#[test]
fn names_nobody_for_an_effect_whose_work_on_the_value_is_cut() {
    // A ban put by the content, so without an author, cuts what the garrison adds.
    let banned = "add = { militarism = 20 }\n\
        [[effect]]\nname = \"ban\"\ncut_values = [\"militarism\"]\n\
        [[entity]]\nname = \"yard\"\nprofile = \"place\"";

    assert_eq!(after_bob_puts(banned, 70), "bob");
    assert_eq!(after_bob_puts_under_a_ban(banned, 70), "district");
}
