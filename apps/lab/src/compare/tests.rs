use std::fs;

use super::*;

const TRIAL: &str = "../../content/trial";

#[test]
fn reads_what_is_asked() {
    let asked = Asked::read(&["a", "b", "100"]).expect("well asked");

    assert_eq!((asked.years, asked.seeds), (100, SEEDS));
    assert_eq!(asked.after, Path::new("b"));
    for words in [
        &["a"][..],
        &["a", "b", "0"],
        &["a", "b", "x"],
        &["a", "b", "1", "1", "1"],
    ] {
        assert!(Asked::read(words).is_none(), "{words:?}");
    }
}

#[test]
fn gives_both_sides_the_same_chance() {
    // The same content with one more profile that nobody has, named before the others.
    let folder = std::env::temp_dir().join(format!("lab-compare-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    for file in ["catalogue.toml", "world.toml"] {
        fs::copy(Path::new(TRIAL).join(file), folder.join(file)).expect("a copy");
    }
    fs::write(
        folder.join("added.toml"),
        "[[profile]]\nname = \"Attente\"\ntype = \"personnage\"\nparent = \"Personnage\"\n",
    )
    .expect("written");

    let asked = Asked {
        before: Path::new(TRIAL),
        after: &folder,
        years: 3,
        seeds: 2,
        objectives: PathBuf::new(),
    };
    let (before, after) = both(&asked, &[]).expect("both sides");
    fs::remove_dir_all(&folder).expect("removed");

    assert_eq!(before, after);
}

#[test]
fn refuses_an_objective_on_an_act_the_content_does_not_have() {
    let asked = Asked::read(&["x", TRIAL]).expect("well asked");
    let asks = |act: &str| {
        let objective = Objective {
            name: "n".to_owned(),
            bound: objectives::Bound::ActsAYear {
                acts: vec![act.to_owned()],
                at_most: 1.0,
            },
        };
        known(&asked, &[objective])
    };

    assert!(asks("Coup de colère").is_ok());
    // A profile that is not an act can never be done.
    assert!(matches!(
        asks("Humain"),
        Err(CompareError::Objectives { .. })
    ));
    assert!(matches!(
        asks("Sieste"),
        Err(CompareError::Objectives { .. })
    ));
}

#[test]
fn takes_the_objectives_beside_the_content_as_it_would_be() {
    let asked = Asked::read(&["x", "y"]).expect("well asked");

    assert_eq!(asked.objectives, Path::new("y/objectives.toml"));
}

#[test]
fn refuses_an_objective_on_a_name_that_names_nothing() {
    let asked = Asked::read(&["x", TRIAL]).expect("well asked");
    let asks = |property: &str, who: &str| {
        let objective = Objective {
            name: "n".to_owned(),
            bound: objectives::Bound::Swing {
                property: property.to_owned(),
                of: vec![who.to_owned()],
                at_least: 1.0,
            },
        };
        known(&asked, &[objective]).map_err(|error| error.to_string())
    };

    assert_eq!(asks("Militarisme", "Quartier du temple"), Ok(()));
    for (property, who, wrong) in [
        (
            "Militarsme",
            "Quartier du temple",
            "no property is named `Militarsme`",
        ),
        (
            "Militarisme",
            "Quartier du Temple",
            "no entity is named `Quartier du Temple`",
        ),
    ] {
        let refused = asks(property, who).expect_err("refused");
        assert!(refused.ends_with(wrong), "{refused}");
    }
}
