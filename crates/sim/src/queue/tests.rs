use super::*;

fn at(seconds: u64) -> GameTime {
    GameTime::from_seconds(seconds)
}

#[test]
fn gives_the_earliest_event_first() {
    let mut queue = EventQueue::default();
    queue.schedule(at(20), "late");
    queue.schedule(at(10), "early");

    assert_eq!(queue.pop_due(at(100)), Some((at(10), "early")));
    assert_eq!(queue.pop_due(at(100)), Some((at(20), "late")));
    assert_eq!(queue.pop_due(at(100)), None);
}

#[test]
fn keeps_the_scheduling_order_at_the_same_date() {
    let mut queue = EventQueue::default();
    queue.schedule(at(10), "b");
    queue.schedule(at(10), "a");

    assert_eq!(queue.pop_due(at(10)), Some((at(10), "b")));
    assert_eq!(queue.pop_due(at(10)), Some((at(10), "a")));
}

#[test]
fn holds_back_an_event_that_is_not_due() {
    let mut queue = EventQueue::default();
    queue.schedule(at(11), "later");

    assert_eq!(queue.pop_due(at(10)), None);
    assert_eq!(queue.len(), 1);
    assert!(!queue.is_empty());
}
