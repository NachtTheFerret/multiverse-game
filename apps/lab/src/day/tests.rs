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
    let report = run_acts(60).expect("a sound load");

    assert!(
        report
            .starts_with("60 people, 40 properties, one act each, 3 effects, 50 triggers: median ")
    );
    // Someone acted: the world is not the one in which nobody does.
    let idle = run(60).expect("a sound load");
    assert_ne!(report.lines().last(), idle.lines().last());
}
