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

    let order: Vec<_> = line.iter().map(|w| w.traveller).collect();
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

#[test]
fn finds_who_waits_after_it_was_saved_and_no_one_who_has_left() {
    let mut line = Line::new(at(0));
    for counter in 1..=3 {
        line.join(at(0), id(counter), false);
    }
    line.leave(id(2));
    line.pop();

    let saved = rmp_serde::to_vec_named(&line).expect("a line");
    let read: Line = rmp_serde::from_slice(&saved).expect("a line");

    for line in [&line, &read] {
        assert_eq!(
            [1, 2, 3].map(|counter| line.holds(id(counter))),
            [false, false, true]
        );
        assert_eq!(line.position(id(3)), Some(0));
    }
}

#[test]
fn counts_the_turn_at_an_entrance_never_shut_as_it_counts_any_other() {
    for (at_once, every, used, since) in [(1, 60, 1, 0), (3, 10, 2, 5), (2, 60, 5, 0), (4, 7, 0, 3)]
    {
        let flow = Flow { at_once, every };
        let mut line = Line::new(at(since));
        line.used = used;
        for (date, ahead) in [0, 1, 4, 9, 30, 90]
            .into_iter()
            .flat_map(|date| (0..40).map(move |a| (date, a)))
        {
            let date = at(date.max(since));
            for line in [None, Some(&line)] {
                let read = turn(line, flow, date, ahead, Some);
                assert_eq!(Some(turn_always_open(line, flow, date, ahead)), read);
            }
        }
    }
}
