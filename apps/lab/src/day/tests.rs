use super::*;

#[test]
fn builds_a_load_that_holds_and_computes_its_days() {
    let report = run(60).expect("a sound load");

    assert!(
        report.starts_with("60 people, 40 properties, 200 links, 3 effects, 50 triggers: median ")
    );
}

#[test]
fn has_each_act_when_the_cost_of_acts_is_asked() {
    let (report, world) = measure(60, Load::Acts).expect("a sound load");

    assert!(
        report
            .starts_with("60 people, 40 properties, one act each, 3 effects, 50 triggers: median ")
    );
    // Each of them, each day from the second on: without it the day of acts would time nothing.
    let acts: usize = world.regions().map(|region| region.facts().count()).sum();
    assert_eq!(acts, 60 * (DAYS - 1));
}
