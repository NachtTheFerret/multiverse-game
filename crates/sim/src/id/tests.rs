use super::*;

struct Thing;

fn region(number: u32) -> RegionId {
    RegionId::new(number).expect("a test region fits")
}

#[test]
fn keeps_the_region_and_the_counter_apart() {
    let id = Id::<Thing>::new(region(RegionId::MAX), COUNTER_MAX);

    assert_eq!(id.region(), region(RegionId::MAX));
    assert_eq!(id.counter(), COUNTER_MAX);
    assert_eq!(id.bits(), u64::MAX);
}

#[test]
fn orders_by_region_then_by_counter() {
    let last_of_first = Id::<Thing>::new(region(1), COUNTER_MAX);
    let first_of_second = Id::<Thing>::new(region(2), 0);

    assert!(last_of_first < first_of_second);
}

#[test]
fn refuses_a_region_past_24_bits() {
    let number = RegionId::MAX + 1;

    assert_eq!(RegionId::new(number), Err(RegionOutOfRange(number)));
}

#[test]
#[should_panic(expected = "past 40 bits")]
fn stops_on_a_counter_past_40_bits() {
    Id::<Thing>::new(region(0), COUNTER_MAX + 1);
}

#[test]
fn comes_back_the_same_after_saving() {
    let id = Id::<Thing>::new(region(7), 42);

    let saved = rmp_serde::to_vec(&id).expect("an identifier can be written");

    assert_eq!(rmp_serde::from_slice::<Id<Thing>>(&saved).ok(), Some(id));
}
