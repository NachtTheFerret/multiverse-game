//! The report, as one HTML page with nothing to fetch. Its words are those of the game's screens,
//! in French.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::Asked;
use super::measure::{Measures, Place, Series};
use super::objectives::Objective;

const STYLE: &str = "body{font:14px system-ui,sans-serif;margin:24px;color:#1f2328}\
table{border-collapse:collapse;margin-bottom:24px}\
th,td{border:1px solid #d0d7de;padding:6px 12px;text-align:left}th{background:#f6f8fa}";

/// The page that shows what differs between the two.
pub fn page(
    asked: &Asked<'_>,
    changed: &[String],
    objectives: &[Objective],
    before: &Measures,
    after: &Measures,
) -> String {
    let mut page = format!(
        "<!doctype html>\n<html lang=\"fr\"><meta charset=\"utf-8\">\
<title>Comparaison avant / après</title><style>{STYLE}</style>\n\
<h1>Comparaison avant / après</h1>\n<p>{} ans · {} mondes de chaque, même hasard</p>\n",
        asked.years, asked.seeds,
    );
    settings(&mut page, asked, changed);
    held(&mut page, asked, objectives, before, after);
    let shown = shown_values(before, after);
    first_year(&mut page, &shown, before, after);
    over_time(&mut page, asked, &shown, before, after);
    look_at(&mut page, asked, &shown, before, after);
    page.push_str("</html>\n");
    page
}

fn settings(page: &mut String, asked: &Asked<'_>, changed: &[String]) {
    let _ = writeln!(
        page,
        "<h2>Changement</h2>\n<p>{} → {}</p>\n<ul>",
        escape(&asked.before.display().to_string()),
        escape(&asked.after.display().to_string()),
    );
    for line in changed {
        let _ = writeln!(page, "<li>{}</li>", escape(line));
    }
    if changed.is_empty() {
        page.push_str("<li>Aucun réglage ne diffère.</li>\n");
    }
    page.push_str("</ul>\n");
}

fn held(
    page: &mut String,
    asked: &Asked<'_>,
    objectives: &[Objective],
    before: &Measures,
    after: &Measures,
) {
    if objectives.is_empty() {
        return;
    }
    page.push_str(
        "<h2>Objectifs</h2>\n<table><tr><th>Objectif</th><th>Avant</th><th>Après</th></tr>\n",
    );
    let years = u64::from(asked.years) * u64::from(asked.seeds);
    for (at, objective) in objectives.iter().enumerate() {
        let _ = write!(page, "<tr><td>{}</td>", escape(&objective.name));
        for measures in [before, after] {
            let (found, met) = objective.judge(at, years, measures);
            let (colour, word) = if met {
                ("#1a7f37", "✓ tenu")
            } else {
                ("#cf222e", "✗ raté")
            };
            let _ = write!(
                page,
                "<td>{found} <span style=\"color:{colour}\">{word}</span></td>"
            );
        }
        page.push_str("</tr>\n");
    }
    page.push_str("</table>\n");
}

// A value that never moves and is the same on both sides says nothing.
fn shown_values<'a>(before: &'a Measures, after: &'a Measures) -> Vec<&'a Place> {
    let keys: BTreeSet<_> = before.values.keys().chain(after.values.keys()).collect();
    keys.into_iter()
        .filter(|key| {
            let (old, new) = (before.values.get(*key), after.values.get(*key));
            old != new || old.is_some_and(|series| series.lowest != series.highest)
        })
        .collect()
}

fn over_time(
    page: &mut String,
    asked: &Asked<'_>,
    shown: &[&Place],
    before: &Measures,
    after: &Measures,
) {
    let years = usize::try_from(asked.years).expect("fewer years than memory");
    let columns: BTreeSet<usize> = [1, 10, years]
        .into_iter()
        .filter(|&year| year <= years)
        .collect();
    page.push_str("<h2>Sur la durée</h2>\n<table><tr><th>Personne</th><th>Valeur</th>");
    for year in &columns {
        let _ = write!(page, "<th>an {year}</th>");
    }
    page.push_str(
        "<th>Plus bas</th><th>Plus haut</th><th>Actes par an</th>\
<th>Cause principale (après)</th></tr>\n",
    );
    // Those who act are listed even when none of their values moves.
    let actors = before
        .acts
        .keys()
        .chain(after.acts.keys())
        .map(|key| &key.0);
    let who: BTreeSet<&String> = shown.iter().map(|key| &key.0).chain(actors).collect();
    for name in who {
        let mut values: Vec<_> = shown.iter().filter(|key| &key.0 == name).collect();
        let none = (name.clone(), "—".to_owned());
        let lone = &&none;
        if values.is_empty() {
            values.push(lone);
        }
        for (row, key) in values.iter().enumerate() {
            let (old, new) = (before.values.get(**key), after.values.get(**key));
            let _ = write!(
                page,
                "<tr><td>{}</td><td>{}</td>",
                escape(&key.0),
                escape(&key.1)
            );
            for &year in &columns {
                cell(page, old, new, |series| series.average(year));
            }
            cell(page, old, new, |series| Some(series.lowest));
            cell(page, old, new, |series| Some(series.highest));
            if row == 0 {
                let _ = write!(
                    page,
                    "<td rowspan=\"{}\">{}</td>",
                    values.len(),
                    acts(asked, name, before, after)
                );
            }
            let cause = new.and_then(Series::main_cause).unwrap_or("—");
            let _ = writeln!(page, "<td>{}</td></tr>", escape(cause));
        }
    }
    page.push_str("</table>\n");
}

fn cell(
    page: &mut String,
    before: Option<&Series>,
    after: Option<&Series>,
    read: impl Fn(&Series) -> Option<i64>,
) {
    let shown = |series: Option<&Series>| {
        series
            .and_then(&read)
            .map_or("—".to_owned(), |value| points(value).to_string())
    };
    let _ = write!(page, "<td>{} → <b>{}</b></td>", shown(before), shown(after));
}

// Rounded to the nearest point.
fn points(thousandths: i64) -> i64 {
    (thousandths + 500).div_euclid(1_000)
}

// How often an entity does an act in a year, on each side, as written.
fn a_year(asked: &Asked<'_>, key: &(String, String), measures: &Measures) -> String {
    let years = u64::from(asked.years) * u64::from(asked.seeds);
    let times = measures.acts.get(key).copied().unwrap_or(0);
    // In tenths, rounded, so that an act every other year still shows.
    let tenths = (times * 10 + years / 2).checked_div(years).unwrap_or(0);
    format!("{},{}", tenths / 10, tenths % 10)
}

fn acts(asked: &Asked<'_>, name: &str, before: &Measures, after: &Measures) -> String {
    let keys: BTreeSet<_> = before
        .acts
        .keys()
        .chain(after.acts.keys())
        .filter(|key| key.0 == name)
        .collect();
    let lines: Vec<_> = keys
        .into_iter()
        .map(|key| {
            format!(
                "{} : {} → <b>{}</b>",
                escape(&key.1),
                a_year(asked, key, before),
                a_year(asked, key, after)
            )
        })
        .collect();
    if lines.is_empty() {
        "0".to_owned()
    } else {
        lines.join("<br>")
    }
}

fn first_year(page: &mut String, shown: &[&Place], before: &Measures, after: &Measures) {
    page.push_str(
        "<h2>Première année : <span style=\"color:#888\">avant</span> / \
<span style=\"color:#0969da\">après</span></h2>\n",
    );
    for key in shown {
        let lines = [
            ("#888", before.values.get(*key)),
            ("#0969da", after.values.get(*key)),
        ];
        chart(page, key, lines);
    }
}

// Both curves on one scale, wide enough for what either reaches.
fn chart(page: &mut String, key: &Place, lines: [(&str, Option<&Series>); 2]) {
    let drawn = || {
        lines
            .iter()
            .filter_map(|(_, series)| *series)
            .flat_map(|series| series.first_year.iter().copied())
    };
    let low = points(drawn().min().unwrap_or(0)).min(0);
    let high = points(drawn().max().unwrap_or(0)).max(100);
    let span = (high - low).max(1);
    let [(_, old), (_, new)] = lines;
    let merged = old
        .zip(new)
        .is_some_and(|(old, new)| old.first_year == new.first_year);
    let height = |value: i64| 10 + (high - value) * 150 / span;
    let _ = write!(
        page,
        "<figure style=\"display:inline-block;margin:0 12px 16px 0\">\
<figcaption><b>{}</b>{}</figcaption><svg width=\"500\" height=\"190\">",
        title(key),
        if merged {
            " (les deux courbes sont confondues)"
        } else {
            ""
        },
    );
    let days = lines
        .iter()
        .filter_map(|(_, series)| *series)
        .map(|series| series.first_year.len())
        .max()
        .unwrap_or(1);
    let _ = write!(
        page,
        "<text x=\"36\" y=\"184\" font-size=\"11\">jour 1</text>\
<text x=\"490\" y=\"184\" font-size=\"11\" text-anchor=\"end\">jour {days}</text>"
    );
    for mark in BTreeSet::from([low, 0, (low + high) / 2, high]) {
        let y = height(mark);
        let _ = write!(
            page,
            "<line x1=\"36\" x2=\"490\" y1=\"{y}\" y2=\"{y}\" stroke=\"#e3e7ec\"/>\
<text x=\"2\" y=\"{}\" font-size=\"11\">{mark}</text>",
            y + 4
        );
    }
    for (colour, series) in lines {
        let Some(series) = series else { continue };
        let last = i64::try_from(series.first_year.len().max(2) - 1).expect("a year of days");
        let mut path = String::new();
        for (day, &value) in (0..).zip(&series.first_year) {
            let _ = write!(path, "{},{} ", 36 + day * 454 / last, height(points(value)));
        }
        let _ = write!(
            page,
            "<polyline fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.8\" points=\"{}\"/>",
            path.trim_end()
        );
    }
    page.push_str("</svg></figure>\n");
}

// « Anger d'Ana », « Anger de Bo ».
fn title(key: &Place) -> String {
    let vowel = key.0.starts_with(['A', 'E', 'É', 'I', 'O', 'U', 'Y']);
    let of = if vowel { "d'" } else { "de " };
    format!("{} {of}{}", escape(&key.1), escape(&key.0))
}

// What moved by this much in the last year, on average, is said to change.
const NOTICED: i64 = 5_000;

fn look_at(
    page: &mut String,
    asked: &Asked<'_>,
    shown: &[&Place],
    before: &Measures,
    after: &Measures,
) {
    let year = usize::try_from(asked.years).expect("fewer years than memory");
    let (mut changed, mut same) = (Vec::new(), Vec::new());
    for key in shown {
        let average = |measures: &Measures| measures.values.get(*key)?.average(year);
        let (Some(old), Some(new)) = (average(before), average(after)) else {
            continue;
        };
        let named = title(key);
        if (new - old).abs() >= NOTICED {
            changed.push(format!("{named} ({} → {})", points(old), points(new)));
        } else {
            same.push(named);
        }
    }
    let keys: BTreeSet<_> = before.acts.keys().chain(after.acts.keys()).collect();
    for key in keys {
        let (old, new) = (a_year(asked, key, before), a_year(asked, key, after));
        if old != new {
            let named = title(&(key.0.clone(), key.1.clone()));
            changed.push(format!("{named} ({old} → {new} par an)"));
        }
    }
    let list = |names: Vec<String>| {
        if names.is_empty() {
            "rien".to_owned()
        } else {
            names.join(", ")
        }
    };
    let _ = writeln!(
        page,
        "<p><b>À regarder</b> (moyenne de l'an {year}) : change nettement : {}. \
Ne change presque pas : {}.</p>",
        list(changed),
        list(same)
    );
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests;
