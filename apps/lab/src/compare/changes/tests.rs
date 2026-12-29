use super::*;

#[test]
fn names_each_setting_changed_added_or_removed() {
    let root = std::env::temp_dir().join(format!("lab-changes-{}", std::process::id()));
    let folder = |name: &str, text: &str| {
        let folder = root.join(name);
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("world.toml"), text).expect("written");
        folder
    };
    let before = folder(
        "before",
        "[rules]\nresistance = 125\nrevive = 17\n[[link]]\nname = \"heat\"\ncoefficient = 20\n",
    );
    let after = folder(
        "after",
        "[rules]\nresistance = 125\nslowest = 1\n[[tag]]\nname = \"new\"\n[[link]]\nname = \"heat\"\ncoefficient = 10\n",
    );

    // What a world should hold to is not one of its settings.
    fs::write(
        after.join("objectives.toml"),
        "[[objective]]\nname = \"calm\"\n",
    )
    .expect("written");

    let lines = changes(&before, &after);
    let same = changes(&before, &before);
    fs::remove_dir_all(&root).expect("removed");

    assert_eq!(
        lines,
        [
            "link « heat », coefficient : 20 → 10",
            "rules, revive : 17 → retiré",
            "rules, slowest : ajouté, 1",
            "tag « new » : ajouté, présent",
        ]
    );
    assert!(same.is_empty());
}
