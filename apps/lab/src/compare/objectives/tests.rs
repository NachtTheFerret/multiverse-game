use super::*;

fn measures() -> Measures {
    let series = |mark| Series {
        years: vec![(0, 200)],
        marks: [(0, mark)].into(),
        ..Series::default()
    };
    let act = |who: &str, act: &str, times| ((who.to_owned(), act.to_owned()), times);
    Measures {
        values: [
            (("Ana".to_owned(), "a".to_owned()), series(4)),
            (("Bo".to_owned(), "a".to_owned()), series(30)),
        ]
        .into(),
        acts: [
            act("Ana", "shout", 5),
            act("Bo", "shout", 7),
            act("Bo", "pray", 90),
        ]
        .into(),
    }
}

fn judged(line: &str) -> (String, bool) {
    let text = format!("[[objective]]\nname = \"n\"\n{line}");
    let file: File = toml::from_str(&text).expect("well written");
    file.objective[0].judge(0, 2, &measures())
}

#[test]
fn counts_the_acts_named_of_the_busiest() {
    let line = "measure = \"acts_a_year\"\nacts = [\"shout\"]\nat_most = 3.0";

    assert_eq!(judged(line), ("3,5".to_owned(), false));
}

#[test]
fn takes_the_worst_share_and_the_fastest_rise() {
    let share = "measure = \"share_beyond\"\nbeyond = 95\nat_most_percent = 20.0";
    let rise = "measure = \"days_to_extreme\"\nfrom = 10\nto = 70\nat_least = 4";

    assert_eq!(judged(share), ("15,0 %".to_owned(), true));
    assert_eq!(judged(rise), ("4 jours".to_owned(), true));
}

#[test]
fn reads_no_objective_from_no_file_and_refuses_a_wrong_one() {
    assert!(read(Path::new("no-such-file")).expect("none").is_empty());
    let wrong = read(Path::new("Cargo.toml"));
    assert!(matches!(wrong, Err(CompareError::Objectives { .. })));
}

#[test]
fn reads_the_objectives_of_the_trial_world() {
    let objectives = read(Path::new("../../content/objectives.toml")).expect("well written");

    assert_eq!(objectives.len(), 5);
}

#[test]
fn compares_the_averages_of_those_named_and_their_later_years() {
    let series = |years: &[i128]| Series {
        years: years.iter().map(|&sum| (sum * 1_000, 1)).collect(),
        ..Series::default()
    };
    let measures = Measures {
        values: [
            (
                ("North".to_owned(), "war".to_owned()),
                series(&[90, 40, 50, 46]),
            ),
            (
                ("South".to_owned(), "war".to_owned()),
                series(&[0, 10, 10, 10]),
            ),
        ]
        .into(),
        ..Measures::default()
    };
    let judged = |line: &str| {
        let text = format!("[[objective]]\nname = \"n\"\nproperty = \"war\"\n{line}");
        let file: File = toml::from_str(&text).expect("well written");
        file.objective[0].judge(0, 1, &measures)
    };
    let spread = "measure = \"spread\"\nof = [\"North\", \"South\"]\nat_least = 49";
    let swing = "measure = \"swing\"\nof = [\"North\", \"South\"]\nat_least = 5";
    let alone = "measure = \"spread\"\nof = [\"North\"]\nat_least = 1";

    assert_eq!(judged(spread), ("49,0".to_owned(), true));
    assert_eq!(judged(swing), ("4,0".to_owned(), false));
    assert_eq!(judged(alone), ("—".to_owned(), false));
}
