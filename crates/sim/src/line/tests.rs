use super::*;
use crate::id::RegionId;

fn at(seconds: u64) -> GameTime {
    GameTime::from_seconds(seconds)
}

fn id(counter: u64) -> Id<Entity> {
    Id::new(RegionId::default(), counter)
}

#[test]
fn puts_those_who_go_first_before_the_others_each_group_as_it_came() {
    let mut line = Line::new(at(0));

    for (counter, first) in [(1, false), (2, true), (3, false), (4, true)] {
        line.join(at(0), id(counter), first);
    }

    let order: Vec<_> = line.waiting.iter().map(|w| w.traveller).collect();
    assert_eq!(order, [id(2), id(4), id(1), id(3)]);
}

#[test]
fn gives_each_the_turn_that_follows_those_ahead() {
    let flow = Flow {
        at_once: 2,
        every: 60,
    };
    let mut line = Line::new(at(0));
    line.count(flow, at(10));

    let turns: Vec<_> = (0..4)
        .map(|ahead| turn(Some(&line), flow, at(20), ahead, Some))
        .collect();

    // One more enters in the current time, then two each time.
    assert_eq!(turns, [20, 70, 70, 130].map(|s| Some(at(s))));
}
