//! A small world shared by the scenarios, and short ways to act on it and read it.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::entity::Entity;
use sim::region::{EntityError, Region};
use sim::time::{GameTime, SECONDS_PER_DAY};

// Trial content made for the scenarios: none of it is game content.
const BASE: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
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
name = "horror"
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
name = "piety"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "taste"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "karma"
kind = "slow_bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "vigour"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1

[[tag]]
name = "alive"
[[tag]]
name = "vampire"
[[tag]]
name = "wolf"

[[profile_type]]
name = "character"
properties = ["anger", "piety", "taste", "karma", "vigour"]

[[profile_type]]
name = "place"
properties = ["militarism", "horror", "anger", "piety"]

[[profile_type]]
name = "ship"
properties = ["vigour"]

[[profile_family]]
name = "curse"
type = "character"

[[profile]]
name = "person"
type = "character"
tags = [{ tag = "alive" }]
values = { vigour = { base = 10 }, taste = { base = 50 } }

[[profile]]
name = "devout elf"
type = "character"
parent = "person"
values = { piety = { base = 60 } }

[[profile]]
name = "vampire"
type = "character"
family = "curse"
parent = "person"
tags = [{ tag = "vampire" }, { tag = "alive", gesture = "removes" }]
effects = ["night blood"]

[[profile]]
name = "werewolf"
type = "character"
family = "curse"
parent = "person"
tags = [{ tag = "wolf" }]

[[profile]]
name = "place"
type = "place"

[[profile]]
name = "town"
type = "place"
parent = "place"
values = { piety = { base = 40 } }

[[profile]]
name = "ship"
type = "ship"
values = { vigour = { base = 50 } }

[[effect]]
name = "night blood"
add = { vigour = 5 }

[[effect]]
name = "healing"
needs = "all"
tags = ["alive"]
add = { vigour = 3 }

[[effect]]
name = "parade"
days = 3
add = { militarism = 90 }

[[effect]]
name = "war drums"
days = 60
add = { militarism = 100 }

[[effect]]
name = "drunk"
days = 2
add = { anger = 30 }

[[effect]]
name = "blessing"
family = "fate"
strength = 1
add = { vigour = 5 }

[[effect]]
name = "death curse"
family = "fate"
strength = 2
days = 2
percent = { vigour = -50 }

[[effect]]
name = "holy water"
cut = ["death curse"]

[[effect]]
name = "sun ward"
cut = ["moon ward"]
add = { vigour = 1 }

[[effect]]
name = "moon ward"
cut = ["sun ward"]
add = { vigour = 2 }

[[effect]]
name = "plague"
days = 2
percent = { vigour = -150 }
"#;

/// A region with the catalogue it was made from.
pub struct World {
    pub catalog: Catalog,
    pub region: Region,
    day: u64,
}

impl World {
    /// The shared rows with those of one scenario: its links and its entities.
    pub fn new(scenario: &str) -> Self {
        Self::of(&format!("{BASE}{scenario}"))
    }

    /// The same, with some of the shared lines written otherwise.
    pub fn with_rules(scenario: &str, changes: &[(&str, &str)]) -> Self {
        let mut base = BASE.to_owned();
        for (from, to) in changes {
            assert!(base.contains(from), "nothing to change: {from}");
            base = base.replacen(from, to, 1);
        }
        Self::of(&format!("{base}{scenario}"))
    }

    fn of(text: &str) -> Self {
        let file = parse(text).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Self {
            catalog,
            region,
            day: 0,
        }
    }

    /// The shared rows, for a scenario that drives the engine itself.
    pub fn rows() -> &'static str {
        BASE
    }

    /// The entity of that name.
    pub fn id(&self, name: &str) -> Id<Entity> {
        let found = self
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some(name));
        found.expect("an entity").id
    }

    fn now(&self) -> GameTime {
        GameTime::from_seconds(self.day * SECONDS_PER_DAY)
    }

    /// Computes the next day.
    pub fn pass_a_day(&mut self) {
        self.day += 1;
        let now = self.now();
        self.region
            .beat(&self.catalog, now, 1)
            .expect("a sound region");
    }

    /// Computes that many days.
    pub fn pass_days(&mut self, count: u32) {
        for _ in 0..count {
            self.pass_a_day();
        }
    }

    /// A value, or why it cannot be read.
    pub fn try_read(&self, entity: &str, property: &str) -> Result<String, EntityError> {
        let property = self.catalog.properties().find(|p| p.name == property);
        let property = property.expect("a property").id;
        let found = self
            .region
            .resolve(&self.catalog, self.id(entity), property)?;
        Ok(found.value.to_string())
    }

    /// A value the entity has.
    pub fn read(&self, entity: &str, property: &str) -> String {
        self.try_read(entity, property).expect("its property")
    }

    /// A value, to compare.
    pub fn number(&self, entity: &str, property: &str) -> f64 {
        self.read(entity, property).parse().expect("a number")
    }

    /// Days passed until something holds, and no more than ten years of them.
    pub fn days_until(&mut self, holds: impl Fn(&Self) -> bool) -> u32 {
        for day in 0..3_640 {
            if holds(self) {
                return day;
            }
            self.pass_a_day();
        }
        panic!("still not there after ten years");
    }

    /// A value after each of the next days.
    pub fn days_of(&mut self, count: usize, entity: &str, property: &str) -> Vec<String> {
        (0..count)
            .map(|_| {
                self.pass_a_day();
                self.read(entity, property)
            })
            .collect()
    }

    /// Puts an effect on an entity today.
    pub fn put(&mut self, entity: &str, effect: &str) {
        let effect = self.catalog.effects().find(|e| e.name == effect);
        let effect = effect.expect("an effect").id;
        let (id, now) = (self.id(entity), self.now());
        self.region
            .add_effect(&self.catalog, id, effect, now)
            .expect("accepted");
    }

    /// Adds a profile to an entity today.
    pub fn gain(&mut self, entity: &str, profile: &str) -> Result<(), EntityError> {
        let profile = self.catalog.profiles().find(|p| p.name == profile);
        let profile = profile.expect("a profile").id;
        let (id, now) = (self.id(entity), self.now());
        self.region.add_profile(&self.catalog, id, profile, now)
    }

    /// Moves where an entity lives.
    pub fn move_home(&mut self, entity: &str, home: &str) {
        let (id, home) = (self.id(entity), self.id(home));
        self.region.set_home(id, Some(home)).expect("accepted");
    }

    /// The names of its tags, sorted.
    pub fn tags(&self, entity: &str) -> Vec<&str> {
        let found = self.region.tags(&self.catalog, self.id(entity));
        let mut names: Vec<_> = found
            .expect("known")
            .into_iter()
            .map(|tag| self.catalog.tag(tag.tag).expect("a tag").name.as_str())
            .collect();
        names.sort_unstable();
        names
    }

    /// Who one link reads for a property of an entity, the heaviest first.
    pub fn sources_of(&self, entity: &str, property: &str, link: &str) -> Vec<&str> {
        let property = self.catalog.properties().find(|p| p.name == property);
        let property = property.expect("a property").id;
        let link = self.catalog.links().find(|l| l.name == link);
        let link = link.expect("a link").id;
        let pushes = self.region.pushes(&self.catalog, self.id(entity), property);
        let push = pushes.expect("known").into_iter().find(|p| p.link == link);
        let sources = push.expect("it pushes").sources.into_iter();
        sources
            .map(|source| {
                let found = self.region.entity(source.id).expect("known");
                found.name.as_deref().expect("named")
            })
            .collect()
    }

    /// What each link pushes on a property of an entity, by link name.
    pub fn pushes_on(&self, entity: &str, property: &str) -> Vec<(&str, String)> {
        let property = self.catalog.properties().find(|p| p.name == property);
        let property = property.expect("a property").id;
        let pushes = self.region.pushes(&self.catalog, self.id(entity), property);
        let mut found: Vec<_> = pushes
            .expect("known")
            .into_iter()
            .map(|push| {
                let link = self.catalog.links().find(|l| l.id == push.link);
                (link.expect("a link").name.as_str(), push.amount.to_string())
            })
            .collect();
        found.sort();
        found
    }
}
