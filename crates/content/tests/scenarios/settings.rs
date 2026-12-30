//! Every value of a content file is a setting: changing it, without touching the code, changes
//! the world. A field added to the files makes this fail until it has its case here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::{EntityError, Region};
use sim::time::{GameTime, SECONDS_PER_DAY};

const BASE: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
speed = "will"
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "militarism"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4
[[property]]
name = "anger"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4
splits_groups = true
[[property]]
name = "karma"
kind = "slow_bar"
carried_by = "mind"
min = -100
max = 100
speed = 4
[[property]]
name = "will"
kind = "number"
carried_by = "mind"
min = 0
max = 1000
speed = 1

[[tag]]
name = "marked"
[[tag]]
name = "chosen"
[[tag]]
name = "room"

[[profile_type]]
name = "character"
properties = ["anger", "karma", "will"]
[[profile_type]]
name = "place"
properties = ["militarism", "anger", "will"]
[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "person"
type = "character"
values = { will = { base = 15 } }
[[profile]]
name = "place"
type = "place"
tags = [{ tag = "room" }]
[[profile]]
name = "act"
type = "act"

[[entity]]
name = "district"
profile = "place"
values = { militarism = 90 }
[[entity]]
name = "one"
profile = "person"
home = "district"
location = "district"
"#;

// Rows several cases share.
const LINK: &str = r#"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
coefficient = 5
scope = "contents"
"#;

const ACT: &str = r#"
[[profile]]
name = "outburst"
type = "act"
parent = "act"
trigger = "ready"
effects = ["outburst"]
[[trigger]]
name = "ready"
when = [{ property = "will", at_least = 1 }]
wait_days = 3
[[effect]]
name = "outburst"
actions = [ACTION]
"#;

// A hull that is no place, with a cabin, and someone sent into it.
const HULL: &str = r#"
[[profile]]
name = "cabin"
type = "place"
parent = "place"
values = { militarism = { base = 90 } }
[[profile]]
name = "bare"
type = "place"
parent = "place"
[[profile]]
name = "hull"
type = "character"
parent = "person"
rooms = [{ name = "cabin", profile = "cabin" }]
[[entity]]
name = "ship"
profile = "hull"
[[entity]]
name = "two"
profile = "person"
location = "ship"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
coefficient = 5
scope = "contents"
"#;

// A boat going to a port that says how large it takes.
const DOCK: &str = "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\nvalues = { will = 5 }\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n";

// Two acts a trip may note.
const NOTED: &str = "[[profile]]\nname = \"landed\"\ntype = \"act\"\nparent = \"act\"\n[[profile]]\nname = \"moored\"\ntype = \"act\"\nparent = \"act\"\n";

// What the boat of the dock is harmed by for sure, on its way.
const HARM: &str = "[[effect]]\nname = \"burn\"\nadd = { pace = 1 }\n[[zone]]\naround = \"district\"\nouter = 1000000\npace = 100\ndanger = 100\neffect = \"burn\"\n";

// Shocks on the boat of the dock, and what takes them.
fn shield_cases() -> Vec<Case> {
    let near = DOCK.replace("distance = 100000", "distance = 1000");
    let shocked = [HARM, "damage = 5\n"].concat();
    let harmed = [DOCK, NOTED, &shocked].concat();
    let docked = [&near, NOTED, &shocked].concat();
    // A port whose clearing starts a kilometre from where the boat leaves, and a long lag.
    let swift = DOCK.replace("pace = { base = 1 }", "pace = { base = 50 }");
    let short = near
        .replace("values = { will = 5 }", "values = { will = 999 }")
        .replace("[[profile_type]]", "[[property]]\nname = \"lag\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 10000000\nspeed = 1\n[[profile_type]]")
        .replace("properties = [\"will\", \"pace\"]", "properties = [\"will\", \"pace\", \"lag\"]")
        .replace("pace = { base = 1 } }", "pace = { base = 50 }, lag = { base = 1000000 } }");
    let set = |table, field, rows: &str, also, from, to| Case {
        also,
        ..case(table, field, rows, from, to)
    };
    let noted = "\naccepted_risk = 100\ntrip_acts = { harmed = \"landed\" }";
    vec![
        set(
            "rules",
            "protection",
            &harmed,
            noted,
            "resistance = 125",
            "resistance = 125\nprotection = { shield = \"will\" }",
        ),
        set(
            "protection",
            "shield",
            &harmed,
            "\naccepted_risk = 100\ntrip_acts = { harmed = \"landed\" }\nprotection = { shield = \"will\" }",
            "shield = \"will\"",
            "shield = \"pace\"",
        ),
        set(
            "protection",
            "recharge",
            &harmed,
            "\naccepted_risk = 100\ntrip_acts = { harmed = \"landed\" }\nprotection = { shield = \"will\", recharge = \"will\" }",
            "recharge = \"will\"",
            "recharge = \"pace\"",
        ),
        // Broken down on the way, it never arrives.
        set(
            "protection",
            "hull",
            &docked,
            "\naccepted_risk = 100\ntrip_acts = { arrived = \"landed\" }\nprotection = { hull = \"will\" }",
            "hull = \"will\"",
            "",
        ),
        // Cruising with its shield down, unless it is one that stays up.
        set(
            "protection",
            "kept",
            &[&swift, NOTED, &shocked].concat(),
            "\naccepted_risk = 100\nmodes = [{ speed = \"pace\", lowers_shields = true }]\ntrip_acts = { harmed = \"landed\" }\nprotection = { shield = \"will\", kept = \"will\" }",
            ", kept = \"will\"",
            "",
        ),
        // Out of cruise just after leaving, it flies the rest while its shield comes up.
        set(
            "protection",
            "raise",
            &[&short, NOTED, &shocked].concat(),
            "\naccepted_risk = 100\nmodes = [{ speed = \"pace\", lowers_shields = true, clear_of = \"will\" }]\ntrip_acts = { harmed = \"landed\" }\nprotection = { shield = \"will\", raise = \"lag\" }",
            ", raise = \"lag\"",
            "",
        ),
        set(
            "trip_acts",
            "broken",
            &[DOCK, NOTED, &shocked].concat(),
            "\naccepted_risk = 100\ntrip_acts = { broken = \"landed\" }\nprotection = { hull = \"will\" }",
            "broken = \"landed\"",
            "broken = \"moored\"",
        ),
        set(
            "zone",
            "damage",
            &harmed,
            "\naccepted_risk = 100\ntrip_acts = { harmed = \"landed\" }\nprotection = { shield = \"will\" }",
            "damage = 5",
            "damage = 20",
        ),
    ]
}

fn trip_cases() -> Vec<Case> {
    // There after the first day, so a world already living sees it, and within the days played.
    let near = DOCK.replace("distance = 100000", "distance = 1000");
    let docked = [&near, NOTED].concat();
    let harmed = [DOCK, NOTED, HARM].concat();
    vec![
        case(
            "rules",
            "trip_acts",
            &docked,
            "resistance = 125",
            "resistance = 125\ntrip_acts = { arrived = \"landed\" }",
        ),
        Case {
            also: "\ntrip_acts = { arrived = \"landed\" }",
            ..case(
                "trip_acts",
                "arrived",
                &docked,
                "arrived = \"landed\"",
                "arrived = \"moored\"",
            )
        },
        Case {
            also: "\naccepted_risk = 100\ntrip_acts = { harmed = \"landed\" }",
            ..case(
                "trip_acts",
                "harmed",
                &harmed,
                "harmed = \"landed\"",
                "harmed = \"moored\"",
            )
        },
    ]
}

// A rock the boat of the dock finds in its way, and how much room its captain keeps off it.
const ROCK: &str = "[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000 }\n[[zone]]\naround = \"rock\"\nouter = 20000\npace = 0\n";

// A way the boat and the cart of the dock both take.
fn road(field: &'static str, also: &str, from: &str, to: &str) -> Case {
    let rows = [
        DOCK,
        "[[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[effect]]\nname = \"burn\"\nadd = { pace = 1 }\n[[effect]]\nname = \"chill\"\nadd = { pace = 2 }\n[[way]]\nbetween = [\"district\", \"port\"]\nseconds = 60000\n",
        also,
    ]
    .concat();
    case("way", field, &rows, from, to)
}

fn way_cases() -> Vec<Case> {
    let barred = [DOCK, ROCK].concat();
    let narrow = "\nways = { margin = [10, 10] }";
    let bowed = "\nways = { margin = [10, 10], bulge = 80 }";
    let sized = "\ndocking = { size = \"pace\", largest = \"pace\" }\nways = { margin = [10, 10] }";
    let set = |field, rows: &str, also, from, to| Case {
        also,
        ..case("ways", field, rows, from, to)
    };
    vec![
        road(
            "at_once",
            "at_once = 1\ninterval = 150000\n",
            "at_once = 1",
            "at_once = 2",
        ),
        road(
            "interval",
            "at_once = 1\ninterval = 150000\n",
            "interval = 150000",
            "interval = 10",
        ),
        road(
            "chance",
            "chance = 1\neffect = \"burn\"\n",
            "chance = 1\n",
            "chance = 100\n",
        ),
        road(
            "effect",
            "chance = 100\neffect = \"burn\"\n",
            "effect = \"burn\"",
            "effect = \"chill\"",
        ),
        case(
            "rules",
            "ways",
            DOCK,
            "resistance = 125",
            "resistance = 125\nways = { margin = [0, 0], bulge = 80 }",
        ),
        set("margin", &barred, narrow, "[10, 10]", "[150, 150]"),
        set(
            "margin_per_size",
            &barred,
            sized,
            "[10, 10] }",
            "[10, 10], margin_per_size = 150 }",
        ),
        set(
            "bulge",
            DOCK,
            narrow,
            "[10, 10] }",
            "[10, 10], bulge = 80 }",
        ),
        set(
            "skew",
            DOCK,
            bowed,
            "bulge = 80 }",
            "bulge = 80, skew = 100 }",
        ),
        set(
            "side",
            &barred,
            narrow,
            "[10, 10] }",
            "[10, 10], side = 50 }",
        ),
        set(
            "sweep",
            &barred,
            narrow,
            "[10, 10] }",
            "[10, 10], sweep = [100, 100] }",
        ),
    ]
}

// Someone whose anger pushes against itself, so that it turns back every few days.
const SEESAW: &str = r#"
[[link]]
name = "seesaw"
from = "anger"
to = "anger"
coefficient = -30
scope = "self"
[[profile]]
name = "restless"
type = "character"
parent = "person"
values = { anger = { speed = 20 } }
[[entity]]
name = "two"
profile = "restless"
home = "district"
values = { anger = 20 }
"#;

// A push one gets used to, and a second one, new for long, of the same theme.
const WORN: &str = r#"days = 2
lasting = 40
theme = "war"
[[link]]
name = "drill"
from = "will"
to = "anger"
coefficient = 5
scope = "self"
days = 900
theme = "war"
"#;

struct Case {
    table: &'static str,
    field: &'static str,
    rows: String,
    from: String,
    to: String,
    // Whether the years are a few days long and only one is kept.
    short: bool,
    // Rules both sides are played with.
    also: &'static str,
}

// The shared rows a case is played on.
fn base(case: &Case) -> String {
    let mut rules = String::from("resistance = 125");
    if case.short {
        rules.push_str("\ndays_per_year = 5\nfact_years = 1");
    }
    rules.push_str(case.also);
    BASE.replacen("resistance = 125", &rules, 1)
}

fn case(table: &'static str, field: &'static str, rows: &str, from: &str, to: &str) -> Case {
    let rows = rows.to_owned();
    Case {
        table,
        field,
        rows,
        from: from.to_owned(),
        to: to.to_owned(),
        short: false,
        also: "",
    }
}

fn act(action: &str) -> String {
    ACT.replace("ACTION", action)
}

// An effect worn by "one" from the start.
fn worn(effect: &str) -> String {
    format!("effects = [\"worn\"]\n[[effect]]\nname = \"worn\"\n{effect}\n")
}

const MARKED: &str = "[[profile]]\nname = \"child\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[entity]]\nname = \"two\"\nprofile = \"child\"\n";

// A bar whose speed follows the will of its bearer, which a link of their own will pushes up
// from 50, or down.
fn nerve(pace: &str, coefficient: i64) -> String {
    format!(
        r#"[[property]]
name = "nerve"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4
{pace} = {{ property = "will", more = "faster" }}
[[profile_type]]
name = "tense"
properties = ["nerve", "will"]
[[profile]]
name = "tense"
type = "tense"
values = {{ nerve = {{ base = 50 }}, will = {{ base = 15 }} }}
[[link]]
name = "nerves"
from = "will"
to = "nerve"
coefficient = {coefficient}
scope = "self"
[[entity]]
name = "two"
profile = "tense"
"#
    )
}

// One case for each of the four levels: a source sitting right on it, then just under it.
fn level_cases() -> Vec<Case> {
    let levels = [16, 46, 71, 89];
    (0..levels.len())
        .map(|index| {
            let rows = format!(
                "{LINK}[[entity]]\nname = \"post\"\nprofile = \"place\"\nvalues = {{ militarism = {} }}\n[[entity]]\nname = \"two\"\nprofile = \"person\"\nhome = \"post\"\n",
                levels[index]
            );
            let mut raised = levels;
            raised[index] += 1;
            case("rules", "levels", &rows, &format!("levels = {levels:?}"), &format!("levels = {raised:?}"))
        })
        .collect()
}

// One case for each of the nine reactions: a sensitivity in its segment.
fn reaction_cases() -> Vec<Case> {
    let reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200];
    let sensitivities = [-90, -75, -50, -20, 0, 20, 50, 75, 90];
    let link = LINK.replace(
        "coefficient = 5",
        "coefficient = 5\nsensitivity = \"karma\"",
    );
    (0..reactions.len())
        .map(|index| {
            let rows = format!(
                "{link}[[entity]]\nname = \"two\"\nprofile = \"person\"\nhome = \"district\"\nvalues = {{ karma = {} }}\n",
                sensitivities[index]
            );
            let mut changed = reactions;
            changed[index] += 10;
            case("rules", "reactions", &rows, &format!("{reactions:?}"), &format!("{changed:?}"))
        })
        .collect()
}

// A crisis at a risk, one case for each thing that shapes it.
fn risk_cases() -> Vec<Case> {
    const RISK: &str = "risk_from = 0, risk_to = 20, percent = 100, less_with = \"will\"";
    let text = act("{ change = \"karma\", by = 5 }").replace("at_least = 1", RISK);
    let case = |table, field, from: &str, to: &str| case(table, field, &text, from, to);
    let rules = |line: &str| format!("resistance = 125\n{line}");
    vec![
        case("when", "risk_from", "risk_from = 0", "risk_from = 18"),
        case("when", "risk_to", "risk_to = 20", "risk_to = 60"),
        case("when", "percent", "percent = 100", "percent = 10"),
        self::case(
            "when",
            "curve",
            &text.replace("risk_to = 20", "risk_to = 60"),
            "percent = 100",
            "percent = 100, curve = 1",
        ),
        case("when", "less_with", ", less_with = \"will\"", ""),
        case("when", "more_with", "less_with", "more_with"),
        case(
            "rules",
            "risk_ratio",
            "resistance = 125",
            &rules("risk_ratio = [25, 100]"),
        ),
    ]
}

// An act got used to, one case for each thing that shapes it.
fn habit_cases() -> Vec<Case> {
    const WEARS: &str = "wears = { times = 2, lasting = 10, recover_days = 60 }";
    let text = act(&format!(
        "{{ change = \"karma\", by = 20, lasting = true, {WEARS} }}"
    ));
    let case = |table, field, from: &str, to: &str| case(table, field, &text, from, to);
    let paced = text.replace(
        "recover_days = 60",
        "recover_days = 60, days_property = \"will\", days_with = \"shorter\"",
    );
    vec![
        case("actions", "wears", &format!(", {WEARS}"), ""),
        case("wears", "times", "times = 2", "times = 9"),
        case("wears", "lasting", "lasting = 10", "lasting = 90"),
        case(
            "wears",
            "recover_days",
            "recover_days = 60",
            "recover_days = 1",
        ),
        self::case(
            "wears",
            "days_property",
            &paced.replace("days_property = \"will\"", "days_property = \"karma\""),
            "days_property = \"karma\"",
            "days_property = \"will\"",
        ),
        self::case("wears", "days_with", &paced, "\"shorter\"", "\"longer\""),
    ]
}

// Who an act is aimed at: a neighbour stirs the district up, and its anger sets one off.
fn aim_cases() -> Vec<Case> {
    let deed = |name: &str, will: u8, action: &str, aims: &str| {
        format!(
            "[[profile]]\nname = \"{name}\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"{name}\"\n\
             effects = [\"{name}\"]\n{aims}[[trigger]]\nname = \"{name}\"\n\
             when = [{{ property = \"will\", at_least = {will} }}]\nwait_days = 40\n\
             [[effect]]\nname = \"{name}\"\nactions = [{action}]\n"
        )
    };
    let text = [
        "[[link]]\nname = \"stirred\"\nfrom = \"anger\"\nto = \"anger\"\ncoefficient = 10\nscope = \"contents\"\n"
            .to_owned(),
        deed(
            "stir",
            20,
            "{ on = \"place\", change = \"anger\", by = 30, lasting = true }",
            "",
        ),
        deed("brood", 1, "{ change = \"karma\", by = 1 }", "aims = true\n"),
        "[[entity]]\nname = \"two\"\nprofile = \"person\"\nlocation = \"district\"\nvalues = { will = 30 }\n"
            .to_owned(),
    ]
    .concat()
    // Late enough for the anger to have risen.
    .replace("at_least = 1 }]", "at_least = 1 }, { property = \"anger\", at_least = 16 }]");
    vec![
        case("profile", "aims", &text, "aims = true\n", ""),
        case(
            "rules",
            "author_days",
            &text,
            "resistance = 125",
            "resistance = 125\nauthor_days = 0",
        ),
    ]
}

// What is kept of the past, in years short enough to see it.
fn past_cases() -> Vec<Case> {
    let text = act("{ change = \"karma\", by = 1 }").replace("wait_days = 3", "wait_days = 1");
    let kept = text.replace("trigger = \"ready\"", "trigger = \"ready\"\nkept = false");
    let short = |case| Case {
        short: true,
        ..case
    };
    vec![
        short(case(
            "rules",
            "fact_years",
            &text,
            "fact_years = 1",
            "fact_years = 1000",
        )),
        short(case(
            "rules",
            "days_per_year",
            &text,
            "days_per_year = 5",
            "days_per_year = 500",
        )),
        short(case(
            "profile",
            "kept",
            &kept,
            "kept = false",
            "kept = true",
        )),
    ]
}

fn wear_cases() -> Vec<Case> {
    let worn = format!("{LINK}days = 5\nlasting = 40\n");
    let paced = format!("{worn}days_property = \"will\"\ndays_with = \"shorter\"\n");
    let themed = format!("{LINK}{WORN}");
    // A push that stops for a while, again and again, then comes back.
    let lulled = format!(
        "{}[[effect]]\nname = \"lull\"\nadd = {{ will = -100 }}\ndays = 6\n[[link]]\nname = \"routine\"\nfrom = \"will\"\nto = \"anger\"\ncoefficient = 20\nscope = \"self\"\ndays = 3\nlasting = 0\nrecover_days = 3\n",
        act("{ put_effect = \"lull\" }").replace("wait_days = 3", "wait_days = 12")
    );
    let rules = |line: &str| format!("resistance = 125\n{line}");
    vec![
        case("link", "days", &worn, "days = 5", "days = 20"),
        case(
            "link",
            "response",
            &format!("{LINK}response = \"steps\"\n"),
            "response = \"steps\"",
            "response = \"gradual\"",
        ),
        case("link", "lasting", &worn, "lasting = 40", "lasting = 60"),
        case(
            "link",
            "worsens",
            &format!("{LINK}days = 5\nlasting = 200\nworsens = \"up\"\n"),
            "worsens = \"up\"",
            "worsens = \"down\"",
        ),
        case(
            "link",
            "recover_days",
            &lulled,
            "recover_days = 3",
            "recover_days = 90",
        ),
        case(
            "link",
            "theme",
            &themed,
            "days = 900\ntheme = \"war\"",
            "days = 900\ntheme = \"peace\"",
        ),
        case(
            "link",
            "days_property",
            &paced,
            "days_property = \"will\"",
            "days_property = \"karma\"",
        ),
        case("link", "days_with", &paced, "\"shorter\"", "\"longer\""),
        case(
            "rules",
            "revive",
            &themed,
            "resistance = 125",
            &rules("revive = 100"),
        ),
        case(
            "rules",
            "days_ratio",
            &paced,
            "resistance = 125",
            &rules("days_ratio = [100, 100]"),
        ),
        case(
            "rules",
            "speed_ratio",
            &nerve("fall_pace", -20),
            "resistance = 125",
            &rules("speed_ratio = [100, 100]"),
        ),
        case(
            "property",
            "fall_pace",
            &nerve("fall_pace", -20),
            "\"faster\"",
            "\"slower\"",
        ),
        case(
            "property",
            "rise_pace",
            &nerve("rise_pace", 20),
            "\"faster\"",
            "\"slower\"",
        ),
        case(
            "rules",
            "day_factors",
            &paced.replace("\"will\"", "\"karma\""),
            "resistance = 125",
            &rules("day_factors = [25, 50, 67, 80, 300, 125, 150, 200, 400]"),
        ),
    ]
}

fn cases() -> Vec<Case> {
    let drill = act("{ change = \"will\", by = 5 }");
    vec![
        case("rules", "resistance", LINK, "resistance = 125", "resistance = 500"),
        case(
            "rules",
            "bar",
            &worn("add_max = { anger = 50 }\nadd = { anger = 200 }"),
            "resistance = 125",
            "resistance = 125\nbar = [-120, 120]",
        ),
        case("rules", "max_intensity", LINK, "max_intensity = 4", "max_intensity = 1"),
        case("rules", "max_sensitivity", &LINK.replace("coefficient = 5", "coefficient = 1\nsensitivity = \"will\""), "max_sensitivity = 2", "max_sensitivity = 1"),
        case("rules", "turn_keeps", SEESAW, "resistance = 125", "resistance = 125\nturn_keeps = 20"),
        case("rules", "slowest", SEESAW, "resistance = 125", "resistance = 125\nslowest = 90"),
        case("rules", "calm_days", SEESAW, "resistance = 125", "resistance = 125\ncalm_days = 0"),
        case("rules", "arrived", SEESAW, "resistance = 125", "resistance = 125\narrived = 40"),
        case("rules", "place", HULL, "resistance = 125", "resistance = 125\nplace = \"room\""),
        case("profile", "rooms", HULL, "rooms = [{ name = \"cabin\", profile = \"cabin\" }]", "rooms = []"),
        case("rooms", "name", HULL, "rooms = [{ name = \"cabin\"", "rooms = [{ name = \"berth\""),
        case("rooms", "profile", HULL, "profile = \"cabin\" }]", "profile = \"bare\" }]"),
        case("property", "kind", &act("{ change = \"karma\", by = 50 }"), "name = \"karma\"\nkind = \"slow_bar\"", "name = \"karma\"\nkind = \"bar\""),
        case("property", "min", &worn("add = { karma = -50 }"), "name = \"karma\"\nkind = \"slow_bar\"\ncarried_by = \"mind\"\nmin = -100", "name = \"karma\"\nkind = \"slow_bar\"\ncarried_by = \"mind\"\nmin = -10"),
        case("property", "max", &worn("add = { anger = 50 }"), "name = \"anger\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100", "name = \"anger\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 10"),
        case("property", "speed", LINK, "name = \"anger\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100\nspeed = 4", "name = \"anger\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100\nspeed = 2"),
        case("property", "reference", &LINK.replace("coefficient = 5", "coefficient = 5\nsensitivity = \"will\""), "name = \"will\"\n", "name = \"will\"\nreference = 30\n"),
        case("profile_type", "properties", &worn("add = { karma = 5 }"), "properties = [\"anger\", \"karma\", \"will\"]", "properties = [\"anger\", \"will\"]"),
        case("profile", "parent", "[[profile]]\nname = \"veteran\"\ntype = \"character\"\nparent = \"person\"\nvalues = { will = { base = 30 } }\n[[profile]]\nname = \"recruit\"\ntype = \"character\"\nparent = \"person\"\n[[entity]]\nname = \"two\"\nprofile = \"young\"\n[[profile]]\nname = \"young\"\ntype = \"character\"\nparent = \"recruit\"\n", "parent = \"recruit\"", "parent = \"veteran\""),
        case("profile", "values", "", "values = { will = { base = 15 } }", "values = { will = { base = 25 } }"),
        case("profile", "tags", "", "values = { will = { base = 15 } }", "values = { will = { base = 15 } }\ntags = [{ tag = \"marked\" }]"),
        case("profile", "effects", &worn("add = { will = 1 }").replace("effects = [\"worn\"]\n", ""), "values = { will = { base = 15 } }", "values = { will = { base = 15 } }\neffects = [\"worn\"]"),
        case("profile", "trigger", &format!("{drill}[[trigger]]\nname = \"never\"\nwhen = [{{ property = \"will\", at_least = 999 }}]\nwait_days = 3\n"), "trigger = \"ready\"", "trigger = \"never\""),
        case("values", "has", "", "values = { will = { base = 15 } }", "values = { will = { base = 15 }, karma = { has = false } }"),
        case("values", "base", "", "will = { base = 15 }", "will = { base = 16 }"),
        case("values", "min", &worn("add = { will = -50 }"), "will = { base = 15 }", "will = { base = 15, min = 3 }"),
        case("values", "max", &worn("add = { will = 50 }"), "will = { base = 15 }", "will = { base = 15, max = 15 }"),
        case("values", "speed", LINK, "values = { will = { base = 15 } }", "values = { will = { base = 15 }, anger = { speed = 1 } }"),
        case("tags", "tag", "[[profile]]\nname = \"child\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[entity]]\nname = \"two\"\nprofile = \"child\"\n", "tags = [{ tag = \"marked\" }]", "tags = [{ tag = \"chosen\" }]"),
        case("tags", "gesture", "[[profile]]\nname = \"child\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[entity]]\nname = \"two\"\nprofile = \"child\"\n", "{ tag = \"marked\" }", "{ tag = \"marked\", gesture = \"removes\" }"),
        case("tags", "visibility", "[[profile]]\nname = \"child\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[entity]]\nname = \"two\"\nprofile = \"child\"\n", "{ tag = \"marked\" }", "{ tag = \"marked\", visibility = \"hidden\" }"),
        case("effect", "family", &worn("family = \"a\"\nadd = { will = 1 }").replace("[\"worn\"]", "[\"worn\", \"other\"]").replace("name = \"worn\"", "name = \"other\"\nfamily = \"b\"\nadd = { will = 2 }\n[[effect]]\nname = \"worn\""), "family = \"b\"", "family = \"a\""),
        case("effect", "strength", "effects = [\"low\", \"high\"]\n[[effect]]\nname = \"low\"\nfamily = \"a\"\nstrength = 1\nadd = { will = 1 }\n[[effect]]\nname = \"high\"\nfamily = \"a\"\nstrength = 2\nadd = { will = 2 }\n", "strength = 1", "strength = 3"),
        case("effect", "reaches", &worn("add = { will = 1 }\nreaches = \"self\""), "reaches = \"self\"", "reaches = \"present\""),
        case("effect", "days", &worn("days = 5\nadd = { will = 1 }"), "days = 5", "days = 9"),
        case("effect", "needs", &format!("profiles = [{{ name = \"calm\" }}]\n{}[[profile]]\nname = \"calm\"\ntype = \"character\"\nparent = \"person\"\ntags = [{{ tag = \"marked\" }}]\n", worn("needs = \"all\"\ntags = [\"marked\", \"chosen\"]\nadd = { will = 1 }")), "needs = \"all\"", "needs = \"any\""),
        case("effect", "tags", &worn("tags = []\nadd = { will = 1 }"), "tags = []", "tags = [\"marked\"]"),
        case("effect", "add", &worn("add = { will = 1 }"), "add = { will = 1 }", "add = { will = 2 }"),
        case("effect", "percent", &worn("percent = { will = 10 }"), "percent = { will = 10 }", "percent = { will = 20 }"),
        case("effect", "add_min", &worn("add = { will = -50 }\nadd_min = { will = 1 }"), "add_min = { will = 1 }", "add_min = { will = 2 }"),
        case("effect", "add_max", &worn("add = { anger = 50 }\nadd_max = { anger = -90 }"), "add_max = { anger = -90 }", "add_max = { anger = -80 }"),
        case("effect", "add_speed", &format!("{}{LINK}", worn("add_speed = { anger = 1 }")), "add_speed = { anger = 1 }", "add_speed = { anger = 2 }"),
        case("effect", "cut_values", &worn("add = { will = 1 }\ncut_values = []"), "cut_values = []", "cut_values = [\"will\"]"),
        case("effect", "cut", "effects = [\"gift\", \"ward\"]\n[[effect]]\nname = \"gift\"\nadd = { will = 1 }\n[[effect]]\nname = \"ward\"\ncut = []\n", "cut = []", "cut = [\"gift\"]"),
        case("effect", "actions", &drill, "actions = [{ change = \"will\", by = 5 }]", "actions = []"),
        case("actions", "on", &act("{ on = \"actor\", change = \"will\", by = 5 }"), "on = \"actor\"", "on = \"place\""),
        case("actions", "with_tag", &drill, "by = 5", "by = 5, with_tag = \"marked\""),
        case("actions", "change", &act("{ change = \"will\", by = 5, lasting = true }"), "change = \"will\"", "change = \"anger\""),
        case("actions", "by", &drill, "by = 5", "by = 6"),
        case("actions", "lasting", &act("{ change = \"anger\", by = 20, lasting = false }"), "lasting = false", "lasting = true"),
        case("actions", "add_tag", &act("{ add_tag = \"marked\" }"), "add_tag = \"marked\"", "add_tag = \"chosen\""),
        case("actions", "remove_tag", &format!("tags = []\n{}", act("{ remove_tag = \"chosen\" }")).replace("tags = []\n", "[[profile]]\nname = \"child\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[entity]]\nname = \"two\"\nprofile = \"child\"\n"), "remove_tag = \"chosen\"", "remove_tag = \"marked\""),
        case("actions", "put_effect", &format!("{}[[effect]]\nname = \"small\"\nadd = {{ will = 1 }}\n[[effect]]\nname = \"big\"\nadd = {{ will = 2 }}\n", act("{ put_effect = \"small\" }")), "put_effect = \"small\"", "put_effect = \"big\""),
        case("actions", "remove_effect", &format!("effects = [\"small\", \"big\"]\n{}[[effect]]\nname = \"small\"\nadd = {{ will = 1 }}\n[[effect]]\nname = \"big\"\nadd = {{ will = 2 }}\n", act("{ remove_effect = \"small\" }")), "remove_effect = \"small\"", "remove_effect = \"big\""),
        case("actions", "add_profile", &format!("{}[[profile]]\nname = \"calm\"\ntype = \"character\"\nparent = \"person\"\ntags = [{{ tag = \"marked\" }}]\n[[profile]]\nname = \"wild\"\ntype = \"character\"\nparent = \"person\"\ntags = [{{ tag = \"chosen\" }}]\n", act("{ add_profile = \"calm\" }")), "add_profile = \"calm\"", "add_profile = \"wild\""),
        case("actions", "degree", &format!("{}[[profile]]\nname = \"strong\"\ntype = \"character\"\nparent = \"person\"\neffects = [\"might\"]\n[[effect]]\nname = \"might\"\nadd = {{ will = 10 }}\n", act("{ add_profile = \"strong\", degree = 30 }")), "degree = 30", "degree = 60"),
        case("actions", "remove_profile", &format!("profiles = [{{ name = \"calm\" }}, {{ name = \"wild\" }}]\n{}[[profile]]\nname = \"calm\"\ntype = \"character\"\nparent = \"person\"\ntags = [{{ tag = \"marked\" }}]\n[[profile]]\nname = \"wild\"\ntype = \"character\"\nparent = \"person\"\ntags = [{{ tag = \"chosen\" }}]\n", act("{ remove_profile = \"calm\" }")), "remove_profile = \"calm\"", "remove_profile = \"wild\""),
        case("trigger", "when", &drill, "at_least = 1 }", "at_least = 1 }, { has = \"marked\" }"),
        case("trigger", "chance", &drill, "wait_days = 3", "wait_days = 3\nchance = 0"),
        case("trigger", "wait_days", &drill, "wait_days = 3", "wait_days = 5"),
        case("when", "on", &drill, "{ property = \"will\", at_least = 1 }", "{ on = \"place\", property = \"will\", at_least = 1 }"),
        case("when", "property", &drill, "property = \"will\", at_least = 1", "property = \"karma\", at_least = 1"),
        case("when", "at_least", &drill, "at_least = 1 }", "at_least = 22 }"),
        case("when", "at_most", &act("{ change = \"will\", by = 5 }").replace("at_least = 1", "at_most = 99"), "at_most = 99", "at_most = 1"),
        case("when", "has", &drill.replace("property = \"will\", at_least = 1", "lacks = \"marked\""), "lacks = \"marked\"", "has = \"marked\""),
        case("when", "lacks", &format!("{}{MARKED}", drill.replace("property = \"will\", at_least = 1", "lacks = \"chosen\"")), "lacks = \"chosen\"", "lacks = \"marked\""),
        case("link", "from", LINK, "from = \"militarism\"", "from = \"will\""),
        case("link", "to", LINK, "to = \"anger\"", "to = \"militarism\""),
        case("link", "sensitivity", LINK, "coefficient = 5", "coefficient = 5\nsensitivity = \"will\""),
        case("link", "coefficient", LINK, "coefficient = 5", "coefficient = 6"),
        case("link", "scope", LINK, "scope = \"contents\"", "scope = \"self\""),
        case("link", "here", "[[link]]\nname = \"mood\"\nfrom = \"militarism\"\nto = \"anger\"\ncoefficient = 5\nscope = \"contents\"\n[[entity]]\nname = \"town\"\nprofile = \"place\"\nvalues = { militarism = 80 }\n[[entity]]\nname = \"camp\"\nprofile = \"place\"\nvalues = { militarism = -80 }\n[[entity]]\nname = \"guest\"\nprofile = \"person\"\nhome = \"town\"\nlocation = \"camp\"\n", "scope = \"contents\"", "scope = \"contents\"\nhere = true"),
        case("link", "replaces_copy", "[[link]]\nname = \"echo\"\nfrom = \"militarism\"\nto = \"militarism\"\ncoefficient = 5\nscope = \"contents\"\n[[entity]]\nname = \"town\"\nprofile = \"place\"\nvalues = { militarism = 40 }\n[[entity]]\nname = \"street\"\nprofile = \"place\"\nhome = \"town\"\n", "from = \"militarism\"\nto = \"militarism\"", "replaces_copy = true\nfrom = \"militarism\"\nto = \"militarism\""),
        case("link", "place", "[[property]]\nname = \"contact\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 400\nspeed = 400\nreference = 100\n[[profile_type]]\nname = \"tavern\"\nproperties = [\"contact\"]\n[[profile]]\nname = \"tavern\"\ntype = \"tavern\"\nvalues = { contact = { base = 150 } }\n[[entity]]\nname = \"bar\"\nprofile = \"tavern\"\n[[entity]]\nname = \"two\"\nprofile = \"person\"\nlocation = \"bar\"\nvalues = { anger = 60 }\n[[entity]]\nname = \"three\"\nprofile = \"person\"\nlocation = \"bar\"\n[[link]]\nname = \"talk\"\nfrom = \"anger\"\nto = \"anger\"\ncoefficient = 5\nscope = \"contacts\"\n", "scope = \"contacts\"", "scope = \"contacts\"\nplace = \"contact\""),
        case("entity", "orbit", "orbit = { around = \"district\", distance = 5 }\n", "orbit = { around = \"district\", distance = 5 }\n", ""),
        case("orbit", "around", "orbit = { around = \"district\", distance = 5 }\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 9 }\n", "around = \"district\", distance = 5", "around = \"rock\", distance = 5"),
        case("orbit", "distance", "orbit = { around = \"district\", distance = 5 }\n", "distance = 5", "distance = 6"),
        case("orbit", "days", "orbit = { around = \"district\", distance = 5, days = 4 }\n", "days = 4", "days = 8"),
        case("orbit", "angle", "orbit = { around = \"district\", distance = 5, angle = 10 }\n", "angle = 10", "angle = 20"),
        case("rules", "speed", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "speed = \"will\"", "speed = \"pace\""),
        case("rules", "risk", "[[effect]]\nname = \"burn\"\nadd = { will = 1 }\n[[zone]]\naround = \"port\"\nouter = 10\npace = 100\ndanger = 6\neffect = \"burn\"\n[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "resistance = 125", "resistance = 125\nrisk = \"will\""),
        case("rules", "acceleration", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "resistance = 125", "resistance = 125\nacceleration = \"pace\""),
        // A turn of days shows on a day-long way: it has to coast that long.
        Case {
            also: "\nacceleration = \"will\"\nturn = \"pace\"",
            ..case("rules", "front_braking", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 500000 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 4800 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "resistance = 125", "resistance = 125\nfront_braking = \"will\"")
        },
        Case {
            also: "\nacceleration = \"will\"",
            ..case("rules", "turn", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 500000 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 4800 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "resistance = 125", "resistance = 125\nturn = \"pace\"")
        },
        case("rules", "modes", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 500 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "resistance = 125", "resistance = 125\nmodes = [{ speed = \"pace\" }]"),
        case("rules", "docking", DOCK, "resistance = 125", "resistance = 125\ndocking = { size = \"will\", largest = \"will\" }"),
        Case {
            also: "\ndocking = { size = \"will\", largest = \"will\" }",
            ..case("docking", "size", DOCK, "size = \"will\"", "size = \"pace\"")
        },
        Case {
            also: "\ndocking = { size = \"will\", largest = \"will\" }",
            ..case("docking", "largest", DOCK, "largest = \"will\"", "largest = \"pace\"")
        },
        case("entity", "going", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "going = \"port\"\n", ""),
        case("way", "between", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\n[[way]]\nbetween = [\"district\", \"port\"]\nmetres = 3000\n[[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "between = [\"district\", \"port\"]", "between = [\"district\", \"one\"]"),
        case("way", "metres", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\n[[way]]\nbetween = [\"district\", \"port\"]\nmetres = 3000\n[[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "metres = 3000", "metres = 500000"),
        case("way", "seconds", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\n[[way]]\nbetween = [\"district\", \"port\"]\nseconds = 900000\n[[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "seconds = 900000", "seconds = 60"),
        case("way", "access", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[way]]\nbetween = [\"district\", \"port\"]\naccess = \"open\"\n", "access = \"open\"", "access = \"closed\""),
        case("way", "pass_tag", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"keyed\"\nlocation = \"district\"\ngoing = \"port\"\n[[way]]\nbetween = [\"district\", \"port\"]\naccess = \"reserved\"\npass_tag = \"marked\"\n[[profile]]\nname = \"keyed\"\ntype = \"ship\"\nparent = \"ship\"\ntags = [{ tag = \"marked\" }]\n", "pass_tag = \"marked\"", "pass_tag = \"chosen\""),
        case("entity", "access", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\naccess = \"open\"\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n", "access = \"open\"", "access = \"closed\""),
        case("entity", "pass_tag", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 10 }, pace = { base = 1 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\naccess = \"reserved\"\npass_tag = \"marked\"\n[[entity]]\nname = \"boat\"\nprofile = \"keyed\"\nlocation = \"district\"\ngoing = \"port\"\n[[profile]]\nname = \"keyed\"\ntype = \"ship\"\nparent = \"ship\"\ntags = [{ tag = \"marked\" }]\n", "pass_tag = \"marked\"", "pass_tag = \"chosen\""),
        case("zone", "around", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\n", "around = \"rock\"", "around = \"moon\""),
        case("zone", "inner", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\n", "outer = 10000", "inner = 9000\nouter = 10000"),
        case("zone", "outer", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\n", "outer = 10000", "outer = 20000"),
        case("zone", "pace", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\n", "pace = 50", "pace = 25"),
        case("zone", "eased_by", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\neased_by = \"will\"\n", "eased_by = \"will\"", "eased_by = \"pace\""),
        case("zone", "starts", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\nstarts = 0\n", "starts = 0", "starts = 20"),
        case("zone", "lasts", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\nlasts = 40\n", "lasts = 40", "lasts = 1"),
        case("zone", "every", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 50\nlasts = 1\nevery = 400\n", "every = 400", "every = 2"),
        case("rules", "accepted_risk", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\neffect = \"hurt\"\ndanger = 30\n", "resistance = 125", "resistance = 125\naccepted_risk = 50"),
        case("zone", "danger", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\neffect = \"hurt\"\ndanger = 2\n", "danger = 2", "danger = 30"),
        case("zone", "effect", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\ncross = true\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[effect]]\nname = \"worse\"\nadd = { pace = 9 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\ndanger = 100\neffect = \"hurt\"\n", "effect = \"hurt\"", "effect = \"worse\""),
        case("zone", "crush", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\ncross = true\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[effect]]\nname = \"worse\"\nadd = { pace = 9 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\ndanger = 100\neffect = \"hurt\"\nrock = 1000\ncrush = \"hurt\"\n", "crush = \"hurt\"", "crush = \"worse\""),
        case("zone", "rock", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\ncross = true\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[effect]]\nname = \"worse\"\nadd = { pace = 9 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\ndanger = 100\neffect = \"hurt\"\nrock = 1000\ncrush = \"worse\"\n", "rock = 1000", "rock = 1"),
        Case {
            also: "\ndocking = { size = \"pace\", largest = \"pace\" }\ntrip_acts = { harmed = \"landed\" }\naccepted_risk = 100\nmost_strikes = 4",
            ..case(
                "rules",
                "most_strikes",
                &[DOCK, NOTED, HARM, "rock = 1\n"].concat(),
                "most_strikes = 4",
                "most_strikes = 1",
            )
        },
        case("entity", "cross", "[[property]]\nname = \"pace\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000\nspeed = 1\n[[profile_type]]\nname = \"ship\"\nproperties = [\"will\", \"pace\"]\n[[profile]]\nname = \"ship\"\ntype = \"ship\"\nvalues = { will = { base = 200 }, pace = { base = 50 } }\n[[entity]]\nname = \"port\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 100000 }\n[[entity]]\nname = \"boat\"\nprofile = \"ship\"\nlocation = \"district\"\ngoing = \"port\"\ncross = true\n[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 0 }\n[[entity]]\nname = \"moon\"\nprofile = \"place\"\norbit = { around = \"district\", distance = 50000, angle = 180 }\n[[effect]]\nname = \"hurt\"\nadd = { pace = 7 }\n[[zone]]\naround = \"rock\"\nouter = 10000\npace = 100\neffect = \"hurt\"\ndanger = 30\n", "cross = true\n", ""),
        case("entity", "profile", "[[profile]]\nname = \"veteran\"\ntype = \"character\"\nparent = \"person\"\nvalues = { will = { base = 30 } }\n", "name = \"one\"\nprofile = \"person\"", "name = \"one\"\nprofile = \"veteran\""),
        case("rules", "tally_days", "headcount = 5\nspread = { anger = { \"3\" = 2 } }\n[[profile]]\nname = \"riot\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"brim\"\neffects = [\"riot\"]\n[[trigger]]\nname = \"brim\"\nwhen = [{ property = \"anger\", at_least = 40, share = 40 }]\nwait_days = 3\n[[effect]]\nname = \"riot\"\nactions = [{ change = \"anger\", by = -30 }]\n", "resistance = 125", "resistance = 125\ntally_days = 1"),
        case("rules", "effect_packets", "headcount = 1000\n[[profile]]\nname = \"riot\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"brim\"\neffects = [\"riot\"]\n[[trigger]]\nname = \"brim\"\nwhen = [{ property = \"anger\", risk_from = -100, risk_to = -99, percent = 5 }]\nwait_days = 1\n[[effect]]\nname = \"riot\"\nactions = [{ put_effect = \"shaken\" }]\n[[effect]]\nname = \"shaken\"\ndays = 10\nadd = { will = 5 }\n", "resistance = 125", "resistance = 125\neffect_packets = 1"),
        case("property", "splits_groups", "headcount = 100\nspread = { anger = { \"-2\" = 30, \"2\" = 40 } }\n", "splits_groups = true", "splits_groups = false"),
        case("rules", "sorting_days", "headcount = 100\nspread = { anger = { \"-2\" = 30, \"2\" = 40 } }\n", "resistance = 125", "resistance = 125\nsorting_days = 0"),
        case("rules", "split_share", "headcount = 100\nspread = { anger = { \"-2\" = 30, \"2\" = 40 } }\n", "resistance = 125", "resistance = 125\nsplit_share = 35"),
        case("rules", "split_segment", "headcount = 100\nspread = { anger = { \"-2\" = 30, \"2\" = 40 } }\n", "resistance = 125", "resistance = 125\nsplit_segment = 2"),
        case("rules", "groups_per_place", "headcount = 100\nspread = { anger = { \"-2\" = 30, \"2\" = 40 } }\n", "resistance = 125", "resistance = 125\ngroups_per_place = 1"),
        case("rules", "crowd_curve", &format!("headcount = 20\n{}", act("{ on = \"present\", change = \"anger\", by = 1 }")), "resistance = 125", "resistance = 125\ncrowd_curve = [[1, 1], [20, 20]]"),
        case("rules", "crowd_habit", &format!("headcount = 20\n{}", act("{ on = \"present\", change = \"anger\", by = 1 }")), "resistance = 125", "resistance = 125\ncrowd_habit = \"will\""),
        case("rules", "merge_gap", "headcount = 20\nspread = { anger = { \"2\" = 4 } }\n[[entity]]\nname = \"twin\"\nprofile = \"person\"\nhome = \"district\"\nlocation = \"district\"\nheadcount = 20\nspread = { anger = { \"2\" = 6 } }\n", "resistance = 125", "resistance = 125\nmerge_gap = 2"),
        case("when", "share", "headcount = 5\nspread = { anger = { \"3\" = 2 } }\n[[profile]]\nname = \"riot\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"brim\"\neffects = [\"riot\"]\n[[trigger]]\nname = \"brim\"\nwhen = [{ property = \"anger\", at_least = 40, share = 40 }]\nwait_days = 3\n[[effect]]\nname = \"riot\"\nactions = [{ change = \"anger\", by = -30 }]\n", "share = 40", "share = 50"),
        case("entity", "headcount", "headcount = 5\n", "headcount = 5", "headcount = 6"),
        case("entity", "parent", "headcount = 5\nparent = \"mob\"\n[[entity]]\nname = \"mob\"\nprofile = \"person\"\nheadcount = 5\n[[entity]]\nname = \"crew\"\nprofile = \"person\"\nheadcount = 5\n", "parent = \"mob\"", "parent = \"crew\""),
        case("entity", "spread", "headcount = 5\nspread = { anger = { \"1\" = 2 } }\n", "\"1\" = 2", "\"1\" = 3"),
        case("entity", "home", &format!("{LINK}[[entity]]\nname = \"far\"\nprofile = \"place\"\n"), "home = \"district\"", "home = \"far\""),
        case("entity", "location", &act("{ on = \"place\", change = \"will\", by = 5 }"), "location = \"district\"\n", ""),
        case("entity", "profiles", "[[profile]]\nname = \"calm\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n", "location = \"district\"", "location = \"district\"\nprofiles = [{ name = \"calm\" }]"),
        case("entity", "effects", &worn("add = { will = 1 }"), "effects = [\"worn\"]", "effects = []"),
        case("entity", "values", "", "values = { militarism = 90 }", "values = { militarism = 80 }"),
        case("profiles", "name", "[[profile]]\nname = \"calm\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"marked\" }]\n[[profile]]\nname = \"wild\"\ntype = \"character\"\nparent = \"person\"\ntags = [{ tag = \"chosen\" }]\n[[entity]]\nname = \"two\"\nprofile = \"person\"\nprofiles = [{ name = \"calm\" }]\n", "profiles = [{ name = \"calm\" }]", "profiles = [{ name = \"wild\" }]"),
        case("profiles", "degree", "profiles = [{ name = \"strong\", degree = 30 }]\n[[profile]]\nname = \"strong\"\ntype = \"character\"\nparent = \"person\"\neffects = [\"might\"]\n[[effect]]\nname = \"might\"\nadd = { will = 10 }\n", "degree = 30", "degree = 60"),
    ]
}

// Fields that move nothing on purpose, and why.
const EXEMPT: &[(&str, &str)] = &[
    // No content sends anyone who is turned away: `trip_facts` plays both.
    ("trip_acts", "no_way"),
    ("trip_acts", "shut"),
    // What a world of several systems starts with is tried in `galaxy.rs`.
    ("entity", "system"),
    ("system", "name"),
    ("system", "x"),
    ("system", "y"),
    ("passage", "between"),
    ("passage", "seconds"),
    ("passage", "access"),
    ("passage", "pass_tag"),
    ("passage", "starts"),
    ("passage", "lasts"),
    ("passage", "every"),
    ("passage", "at_once"),
    ("passage", "interval"),
    ("passage", "smallest"),
    ("passage", "largest"),
    ("passage", "accepts"),
    ("accepts", "property"),
    ("accepts", "at_least"),
    ("accepts", "tag"),
    ("passage", "collapses"),
    ("passage", "chance"),
    ("passage", "effect"),
    ("means", "name"),
    ("means", "range"),
    ("means", "load"),
    ("means", "seconds"),
    ("means", "through"),
    ("transit", "size"),
    ("transit", "patience"),
    ("transit", "usual_patience"),
    ("end", "place"),
    ("end", "owner"),
    ("end", "first"),
    // A bound the links are checked against: a link past it is refused.
    ("rules", "most_lasting"),
    // Names only tell rows apart.
    ("property", "name"),
    ("tag", "name"),
    ("profile_type", "name"),
    ("profile_family", "name"),
    ("profile", "name"),
    ("effect", "name"),
    ("link", "name"),
    ("trigger", "name"),
    ("entity", "name"),
    // What a profile is made for: another one is refused with the file.
    ("profile", "type"),
    // Read when a mind changes body, which is not built (#81).
    ("property", "carried_by"),
    // Families of profiles do not exclude each other yet (#72).
    ("profile", "family"),
    ("profile_family", "type"),
];

// What can be seen of the world on one day.
fn look(seen: &mut String, region: &Region, catalog: &Catalog, day: u64) {
    for entity in region.entities() {
        let name = entity.name.as_deref().unwrap_or_default();
        write!(seen, "{day} {name}:").expect("written");
        for property in catalog.properties() {
            if let Ok(found) = region.resolve(catalog, entity.id, property.id) {
                write!(seen, " {}={}", property.name, found.value).expect("written");
            }
        }
        if region.group(entity.id).is_some() {
            let total = region.total_headcount(entity.id).expect("a group");
            write!(seen, " members={total}").expect("written");
            for property in catalog.properties() {
                if let Ok(counts) = region.distribution(catalog, entity.id, property.id) {
                    write!(seen, " {}={counts:?}", property.name).expect("written");
                }
            }
        }
        for tag in region.tags(catalog, entity.id).expect("known") {
            let row = catalog.tag(tag.tag).expect("a tag");
            write!(seen, " {}/{:?}", row.name, tag.visibility).expect("written");
        }
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        let at = region.position(entity.id, now).expect("known");
        write!(seen, " at={},{}", at.x, at.y).expect("written");
        seen.push('\n');
    }
    let aims: Vec<_> = region.facts().map(|fact| fact.aim).collect();
    writeln!(seen, "facts {aims:?}").expect("written");
    let done = region
        .facts()
        .filter_map(|fact| catalog.profile(fact.act_profile_id));
    let done: Vec<_> = done.map(|act| act.name.as_str()).collect();
    writeln!(seen, "done {done:?}").expect("written");
}

// What can be seen of the world over its first days.
fn history(text: &str) -> String {
    history_of(text, 30)
}

fn history_of(text: &str, days: usize) -> String {
    let file = parse(text).unwrap_or_else(|error| panic!("badly written: {error}\n{text}"));
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let mut seen = String::new();
    for day in 0..=days as u64 {
        if day > 0 {
            let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
            region.beat(&catalog, now, 1).expect("a sound region");
        }
        look(&mut seen, &region, &catalog, day);
    }
    seen
}

#[test]
fn changes_the_world_with_every_setting() {
    let mut still = Vec::new();
    for case in cases()
        .into_iter()
        .chain(level_cases())
        .chain(reaction_cases())
        .chain(wear_cases())
        .chain(risk_cases())
        .chain(trip_cases())
        .chain(shield_cases())
        .chain(way_cases())
        .chain(habit_cases())
        .chain(aim_cases())
        .chain(past_cases())
    {
        // The rows of a case go after the last entity, so that they can begin with its fields.
        let before = format!("{}{}", base(&case), case.rows);
        assert!(
            before.contains(&case.from),
            "{}.{}: nothing to change",
            case.table,
            case.field
        );
        let after = before.replacen(&case.from, &case.to, 1);
        // Shown only when the test fails, to name the case that was refused.
        println!("{}.{}", case.table, case.field);
        if history(&before) == history(&after) {
            still.push(format!("{}.{}: {}", case.table, case.field, case.to));
        }
    }

    assert!(still.is_empty(), "changed without effect: {still:?}");
}

// Fields that leave a living world as it is, on purpose.
const STARTING_POINTS: &[(&str, &str)] = &[
    // Rooms are born with their holder, and one already placed stays where it is.
    ("rules", "place"),
    ("profile", "rooms"),
    ("rooms", "name"),
    ("rooms", "profile"),
    // An effect already running keeps the day it ends on.
    ("effect", "days"),
    // The rows of an entity say where it starts: it is not written over once alive.
    ("entity", "orbit"),
    ("orbit", "around"),
    ("orbit", "distance"),
    ("orbit", "days"),
    ("orbit", "angle"),
    // A trip under way keeps the date it arrives on.
    ("rules", "speed"),
    ("rules", "risk"),
    ("rules", "acceleration"),
    ("rules", "front_braking"),
    ("rules", "turn"),
    ("rules", "modes"),
    ("rules", "docking"),
    ("docking", "size"),
    ("docking", "largest"),
    ("entity", "going"),
    ("way", "between"),
    ("way", "metres"),
    ("way", "seconds"),
    ("way", "access"),
    ("way", "pass_tag"),
    ("entity", "access"),
    ("entity", "pass_tag"),
    ("zone", "around"),
    ("zone", "inner"),
    ("zone", "outer"),
    ("zone", "pace"),
    ("zone", "eased_by"),
    ("zone", "starts"),
    ("zone", "lasts"),
    ("zone", "every"),
    ("rules", "accepted_risk"),
    ("zone", "danger"),
    ("zone", "effect"),
    ("zone", "crush"),
    ("zone", "rock"),
    ("rules", "most_strikes"),
    ("entity", "cross"),
    ("entity", "profile"),
    ("entity", "headcount"),
    ("entity", "parent"),
    ("entity", "spread"),
    ("entity", "home"),
    ("entity", "location"),
    ("entity", "profiles"),
    ("entity", "effects"),
    ("entity", "values"),
    ("profiles", "name"),
    ("profiles", "degree"),
    // Whether it flies a mode with its shield up was settled when it left.
    ("protection", "kept"),
    ("zone", "damage"),
    ("way", "at_once"),
    ("way", "interval"),
    ("way", "chance"),
    ("way", "effect"),
    ("rules", "ways"),
    ("ways", "margin"),
    ("ways", "margin_per_size"),
    ("ways", "bulge"),
    ("ways", "skew"),
    ("ways", "side"),
    ("ways", "sweep"),
];

// What can be seen of a living world that takes the settings of `new` from its second day on.
fn lived(old: &str, new: &str) -> String {
    let mut ids = IdBook::default();
    let file = parse(old).expect("well written");
    let catalog = compile(&file, &mut ids).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let new = parse(new).expect("well written");
    let changed = compile(&new, &mut ids).expect("a sound catalogue");
    let mut seen = String::new();
    for day in 1..=30u64 {
        let settings = if day > 1 { &changed } else { &catalog };
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        region.beat(settings, now, 1).expect("a sound region");
        look(&mut seen, &region, settings, day);
    }
    seen
}

#[test]
fn takes_every_setting_into_a_living_world() {
    let mut still = Vec::new();
    for case in cases()
        .into_iter()
        .chain(level_cases())
        .chain(reaction_cases())
        .chain(wear_cases())
        .chain(risk_cases())
        .chain(trip_cases())
        .chain(shield_cases())
        .chain(way_cases())
        .chain(habit_cases())
        .chain(aim_cases())
        .chain(past_cases())
    {
        let before = format!("{}{}", base(&case), case.rows);
        let after = before.replacen(&case.from, &case.to, 1);
        println!("{}.{}", case.table, case.field);
        if lived(&before, &before) == lived(&before, &after) {
            still.push((case.table, case.field));
        }
    }
    still.dedup();

    assert_eq!(still, STARTING_POINTS);
}

// The loader names what it expects when it meets a field it does not know.
fn expected_fields(text: &str) -> BTreeSet<String> {
    let error = parse(text).expect_err("an unknown field").to_string();
    let (_, listed) = error.split_once("expected").expect("the fields are listed");
    listed
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn has_a_case_for_every_field_of_the_files() {
    let profile = "[[profile]]\nname = \"a\"\ntype = \"b\"\n";
    let tables = [
        ("rules", "[rules]\nzzz = 1\n".to_owned()),
        ("property", "[[property]]\nzzz = 1\n".to_owned()),
        ("tag", "[[tag]]\nzzz = 1\n".to_owned()),
        ("profile_type", "[[profile_type]]\nzzz = 1\n".to_owned()),
        ("profile_family", "[[profile_family]]\nzzz = 1\n".to_owned()),
        ("profile", "[[profile]]\nzzz = 1\n".to_owned()),
        (
            "values",
            format!("{profile}values = {{ x = {{ zzz = 1 }} }}\n"),
        ),
        ("tags", format!("{profile}tags = [{{ zzz = 1 }}]\n")),
        ("docking", "[rules]\ndocking = { zzz = 1 }\n".to_owned()),
        ("trip_acts", "[rules]\ntrip_acts = { zzz = 1 }\n".to_owned()),
        (
            "protection",
            "[rules]\nprotection = { zzz = 1 }\n".to_owned(),
        ),
        ("ways", "[rules]\nways = { zzz = 1 }\n".to_owned()),
        ("rooms", format!("{profile}rooms = [{{ zzz = 1 }}]\n")),
        ("effect", "[[effect]]\nzzz = 1\n".to_owned()),
        (
            "actions",
            "[[effect]]\nname = \"a\"\nactions = [{ zzz = 1 }]\n".to_owned(),
        ),
        (
            "wears",
            "[[effect]]\nname = \"a\"\nactions = [{ wears = { zzz = 1 } }]\n".to_owned(),
        ),
        ("trigger", "[[trigger]]\nzzz = 1\n".to_owned()),
        (
            "when",
            "[[trigger]]\nname = \"a\"\nwhen = [{ zzz = 1 }]\n".to_owned(),
        ),
        ("link", "[[link]]\nzzz = 1\n".to_owned()),
        ("way", "[[way]]\nzzz = 1\n".to_owned()),
        ("zone", "[[zone]]\nzzz = 1\n".to_owned()),
        ("system", "[[system]]\nzzz = 1\n".to_owned()),
        ("passage", "[[passage]]\nzzz = 1\n".to_owned()),
        (
            "accepts",
            "[[passage]]\naccepts = [{ zzz = 1 }]\n".to_owned(),
        ),
        ("means", "[[means]]\nzzz = 1\n".to_owned()),
        ("transit", "[transit]\nzzz = 1\n".to_owned()),
        ("end", "[[end]]\nzzz = 1\n".to_owned()),
        (
            "orbit",
            "[[entity]]\nname = \"a\"\norbit = { zzz = 1 }\n".to_owned(),
        ),
        ("entity", "[[entity]]\nzzz = 1\n".to_owned()),
        (
            "profiles",
            "[[entity]]\nname = \"a\"\nprofile = \"b\"\nprofiles = [{ zzz = 1 }]\n".to_owned(),
        ),
    ];
    let mut covered: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for case in cases()
        .into_iter()
        .chain(level_cases())
        .chain(reaction_cases())
        .chain(wear_cases())
        .chain(risk_cases())
        .chain(trip_cases())
        .chain(shield_cases())
        .chain(way_cases())
        .chain(habit_cases())
        .chain(aim_cases())
        .chain(past_cases())
    {
        covered
            .entry(case.table)
            .or_default()
            .insert(case.field.to_owned());
    }
    for &(table, field) in EXEMPT {
        covered.entry(table).or_default().insert(field.to_owned());
    }

    // A new table is noticed too: those nested in another are not listed at the top.
    let nested = [
        "accepts",
        "docking",
        "trip_acts",
        "protection",
        "ways",
        "rooms",
        "values",
        "tags",
        "actions",
        "wears",
        "when",
        "orbit",
        "profiles",
    ];
    let top: BTreeSet<_> = tables
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .filter(|name| !nested.contains(&name.as_str()))
        .collect();
    assert_eq!(expected_fields("zzz = 1\n"), top);
    for (table, text) in &tables {
        assert_eq!(covered.get(table), Some(&expected_fields(text)), "{table}");
    }
}

// A bar, a slow bar and a number of "one": where they rest, and their lowest and highest.
const KINDS: [(&str, i64, i64, i64); 3] = [
    ("anger", 0, -100, 100),
    ("karma", 0, -100, 100),
    ("will", 15, 0, 1000),
];

// What "one" reads of a property after some days.
fn after(rows: &str, property: &str, days: usize) -> String {
    let seen = history_of(&format!("{BASE}{rows}"), days);
    let line = seen.lines().rev().find(|line| line.contains(" one:"));
    let (_, rest) = line
        .expect("one is there")
        .split_once(&format!(" {property}="))
        .expect("its property");
    rest.split(' ').next().expect("a value").to_owned()
}

#[test]
fn moves_every_kind_of_property_by_an_effect_up_to_its_limit() {
    for (property, rest, min, max) in KINDS {
        let by = |points: i64| {
            after(
                &worn(&format!("add = {{ {property} = {points} }}")),
                property,
                0,
            )
        };

        assert_eq!(by(20), (rest + 20).to_string(), "{property}");
        assert_eq!(by(100_000), max.to_string(), "{property}");
        assert_eq!(by(-100_000), min.to_string(), "{property}");
    }
}

#[test]
fn moves_every_kind_of_property_by_a_link_up_to_its_limit() {
    for (property, rest, min, max) in KINDS {
        let by = |coefficient: i64| {
            let link = LINK
                .replace("to = \"anger\"", &format!("to = \"{property}\""))
                .replace("coefficient = 5", &format!("coefficient = {coefficient}"));
            after(&link, property, 2_000)
        };

        // The militarism of the district is at its fourth level.
        assert_eq!(by(5), (rest + 20).to_string(), "{property}");
        assert_eq!(by(5_000), max.to_string(), "{property}");
        assert_eq!(by(-5_000), min.to_string(), "{property}");
    }
}

#[test]
fn moves_every_kind_of_property_by_an_act_up_to_its_limit() {
    for (property, rest, min, max) in KINDS {
        let by = |points: i64| {
            let deed = format!("{{ change = \"{property}\", by = {points}, lasting = true }}");
            let rows = act(&deed).replace("wait_days = 3", "wait_days = 1000");
            after(&rows, property, 2)
        };

        assert_eq!(by(20), (rest + 20).to_string(), "{property}");
        assert_eq!(by(100_000), max.to_string(), "{property}");
        assert_eq!(by(-100_000), min.to_string(), "{property}");
    }
}

#[test]
fn moves_every_property_of_every_entity_of_the_trial_world() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let mut file = content::read_folder(&folder).expect("the trial content");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let names: Vec<_> = catalog.properties().map(|p| p.name.clone()).collect();
    for name in &names {
        let effect = format!("[[effect]]\nname = \"more {name}\"\nadd = {{ \"{name}\" = 1 }}\n");
        file.append(parse(&effect).expect("well written"));
    }
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let entities: Vec<_> = region.entities().map(|entity| entity.id).collect();

    let mut moved = 0;
    for id in entities {
        for property in catalog.properties() {
            let before = match region.resolve(&catalog, id, property.id) {
                Ok(found) => found,
                Err(EntityError::NotItsProperty(_)) => continue,
                Err(other) => panic!("{}: {other}", property.name),
            };
            let effect = catalog
                .effects()
                .find(|e| e.name == format!("more {}", property.name));
            region
                .add_effect(
                    &catalog,
                    id,
                    effect.expect("made above").id,
                    GameTime::START,
                )
                .expect("accepted");
            let after = region
                .resolve(&catalog, id, property.id)
                .expect("still there");
            assert!(after.value > before.value, "{}", property.name);
            moved += 1;
        }
    }
    assert!(moved > 0);
}
