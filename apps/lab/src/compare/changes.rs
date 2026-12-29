//! Which settings differ between the two folders of content, as they are written.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use toml::{Table, Value};

// Each setting by the table, the row and the field it is written in.
type Settings = BTreeMap<String, String>;

/// One line for each setting added, removed or changed, in the order of their names. A file that
/// cannot be read is left to the loader of content to refuse.
pub fn changes(before: &Path, after: &Path) -> Vec<String> {
    let (before, after) = (settings(before), settings(after));
    let mut lines = Vec::new();
    for (name, old) in &before {
        match after.get(name) {
            Some(new) if new == old => {}
            Some(new) => lines.push(format!("{name} : {old} → {new}")),
            None => lines.push(format!("{name} : {old} → retiré")),
        }
    }
    for (name, new) in &after {
        if !before.contains_key(name) {
            lines.push(format!("{name} : ajouté, {new}"));
        }
    }
    lines.sort();
    lines
}

fn settings(folder: &Path) -> Settings {
    let mut found = Settings::new();
    let Ok(entries) = fs::read_dir(folder) else {
        return found;
    };
    let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let content = path
            .extension()
            .is_some_and(|extension| extension == "toml");
        if !content || path.ends_with(content::OBJECTIVES_FILE) {
            continue;
        }
        let Some(table) = fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.parse::<Table>().ok())
        else {
            continue;
        };
        for (kind, value) in table {
            match value {
                // `[[link]]` and the like: one row for each name.
                Value::Array(rows) => {
                    for row in rows.iter().filter_map(Value::as_table) {
                        let name = row.get("name").and_then(Value::as_str).unwrap_or("?");
                        // A row may be nothing but its name: a tag.
                        found.insert(format!("{kind} « {name} »"), "présent".to_owned());
                        for (field, value) in row.iter().filter(|(field, _)| *field != "name") {
                            found.insert(format!("{kind} « {name} », {field}"), value.to_string());
                        }
                    }
                }
                Value::Table(fields) => {
                    for (field, value) in fields {
                        found.insert(format!("{kind}, {field}"), value.to_string());
                    }
                }
                other => {
                    found.insert(kind, other.to_string());
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
