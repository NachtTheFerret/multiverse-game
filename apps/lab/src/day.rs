//! Times a day of a world at the load of step 0, to see a slowdown from one step to the next.

use std::fmt::Write;
use std::time::Instant;

use sim::photo;
use sim::world::World;
use thiserror::Error;

const PROPERTIES: usize = 40;
const LINKS: usize = 200;
const PER_DISTRICT: usize = 50;
// Carried by each person, each asking for a tag they have.
const EFFECTS: usize = 3;
const TRIGGERS: usize = 50;
// Odd, so that the median is one of the days.
const DAYS: usize = 7;

/// Why the measure could not be taken.
#[derive(Debug, Error)]
pub enum DayError {
    /// The content made for the measure is not well written.
    #[error("the measure wrote content that cannot be read: {0}")]
    Text(String),
    /// The content made for the measure is refused.
    #[error(transparent)]
    Content(#[from] content::ContentError),
    /// A day could not be computed.
    #[error(transparent)]
    Day(#[from] sim::region::EntityError),
}

// What the people of the measured world do in a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Load {
    // Nothing of their own: links push their bars.
    Links,
    // Each does an act that changes a value, and no link pushes.
    Acts,
}

/// The time of a day for that many people, and the fingerprint of the world it leaves.
pub fn run(people: usize) -> Result<String, DayError> {
    measure(people, Load::Links).map(|(report, _)| report)
}

/// The same when each does one act a day, so that the cost of acts shows.
pub fn run_acts(people: usize) -> Result<String, DayError> {
    measure(people, Load::Acts).map(|(report, _)| report)
}

// The report, and the world as the days left it.
fn measure(people: usize, load_of: Load) -> Result<(String, World), DayError> {
    let file = content::parse(&load(people, load_of)).map_err(|e| DayError::Text(e.to_string()))?;
    let catalog = content::compile::compile(&file, &mut Default::default())?;
    let mut world = World::new(1);
    content::galaxy::populate_world(&file, &catalog, &mut world)?;
    let mut times = Vec::new();
    for _ in 0..DAYS {
        let start = Instant::now();
        world.pass_day(&catalog)?;
        times.push(start.elapsed().as_secs_f64());
    }
    times.sort_by(f64::total_cmp);
    let links = match load_of {
        Load::Links => format!("{LINKS} links"),
        Load::Acts => "one act each".to_owned(),
    };
    let report = format!(
        "{people} people, {PROPERTIES} properties, {links}, {EFFECTS} effects, {TRIGGERS} triggers: median {:.3} s, worst {:.3} s\n\
         world after {DAYS} days: {}",
        times[DAYS / 2],
        times[DAYS - 1],
        photo::fingerprint(&world),
    );
    Ok((report, world))
}

// Districts of people who live and are there, one military, with links of every scope but the
// container's.
fn load(people: usize, load_of: Load) -> String {
    let mut text = String::from(
        "[rules]\nlevels = [16, 46, 71, 89]\nresistance = 125\n\
         reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]\n\
         max_intensity = 4\nmax_sensitivity = 2\n",
    );
    let names: Vec<_> = (0..PROPERTIES).map(|i| format!("\"p{i}\"")).collect();
    for name in &names {
        let _ = write!(
            text,
            "[[property]]\nname = {name}\nkind = \"bar\"\ncarried_by = \"mind\"\n\
             min = -100\nmax = 100\nspeed = 4\n"
        );
    }
    let names = names.join(", ");
    for i in 0..EFFECTS {
        let _ = write!(
            text,
            "[[tag]]\nname = \"g{i}\"\n[[effect]]\nname = \"f{i}\"\nfamily = \"f{i}\"\n\
             tags = [\"g{i}\"]\nadd = {{ p{i} = 5 }}\n"
        );
    }
    let carried = (0..EFFECTS)
        .map(|i| format!("\"f{i}\""))
        .collect::<Vec<_>>();
    let tags = (0..EFFECTS)
        .map(|i| format!("{{ tag = \"g{i}\" }}"))
        .collect::<Vec<_>>();
    let (carried, tags) = (carried.join(", "), tags.join(", "));
    for (kind, profile) in [("character", "person"), ("place", "district")] {
        let _ = write!(
            text,
            "[[profile_type]]\nname = \"{kind}\"\nproperties = [{names}]\n\
             [[profile]]\nname = \"{profile}\"\ntype = \"{kind}\"\n"
        );
        if kind == "character" {
            let _ = write!(text, "tags = [{tags}]\neffects = [{carried}]\n");
        }
    }
    for i in 0..TRIGGERS {
        let (one, other) = (i % PROPERTIES, (i + 7) % PROPERTIES);
        let _ = write!(
            text,
            "[[trigger]]\nname = \"t{i}\"\nwait_days = 7\n\
             when = [{{ property = \"p{one}\", at_least = 60 }}, {{ property = \"p{other}\", at_least = 60 }}]\n\
             [[profile]]\nname = \"a{i}\"\ntype = \"character\"\nparent = \"person\"\ntrigger = \"t{i}\"\n"
        );
    }
    let acts = load_of == Load::Acts;
    if acts {
        let last = PROPERTIES - 1;
        let _ = write!(
            text,
            "[[effect]]\nname = \"done\"\nfamily = \"done\"\n\
             actions = [{{ change = \"p0\", by = 1 }}]\n\
             [[trigger]]\nname = \"often\"\nwait_days = 1\n\
             when = [{{ property = \"p{last}\", at_least = 60 }}]\n\
             [[profile]]\nname = \"deed\"\ntype = \"character\"\nparent = \"person\"\n\
             trigger = \"often\"\neffects = [\"done\"]\n"
        );
    }
    let links = if acts { 0 } else { LINKS };
    // What makes the act come up, held by everyone.
    let prompted = if acts {
        format!(", p{} = 80", PROPERTIES - 1)
    } else {
        String::new()
    };
    for i in 0..links {
        let scope = ["self", "contents", "contacts"][i % 3];
        let (from, to) = (i % PROPERTIES, (i * 7 + 1) % PROPERTIES);
        let coefficient = i64::try_from(i % 5).unwrap_or_default() - 2;
        let _ = write!(
            text,
            "[[link]]\nname = \"l{i}\"\nfrom = \"p{from}\"\nto = \"p{to}\"\n\
             coefficient = {coefficient}\nscope = \"{scope}\"\n"
        );
    }
    for district in 0..people.div_ceil(PER_DISTRICT) {
        let _ = write!(
            text,
            "[[entity]]\nname = \"d{district}\"\nprofile = \"district\"\n\
             values = {{ p0 = {} }}\n",
            district % 80
        );
    }
    for person in 0..people {
        let district = person / PER_DISTRICT;
        let _ = write!(
            text,
            "[[entity]]\nname = \"e{person}\"\nprofile = \"person\"\nhome = \"d{district}\"\n\
             location = \"d{district}\"\nvalues = {{ p1 = {}, p5 = -60, p9 = 80{prompted} }}\n",
            person % 70
        );
    }
    text
}

#[cfg(test)]
mod tests;
