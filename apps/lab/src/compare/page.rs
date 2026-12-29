//! The report, as one HTML page with nothing to fetch. Its words are those of the game's screens,
//! in French.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::Asked;
use super::measure::{Measures, Series};

const STYLE: &str = "body{font:14px system-ui,sans-serif;margin:24px;color:#1f2328}\
table{border-collapse:collapse;margin-bottom:24px}\
th,td{border:1px solid #d0d7de;padding:6px 12px;text-align:left}th{background:#f6f8fa}";

/// The page that shows what differs between the two.
pub fn page(asked: &Asked<'_>, before: &Measures, after: &Measures) -> String {
    let years = usize::try_from(asked.years).expect("fewer years than memory");
    let shown: BTreeSet<usize> = [1, 10, years]
        .into_iter()
        .filter(|&year| year <= years)
        .collect();
    let mut page = format!(
        "<!doctype html>\n<html lang=\"fr\"><meta charset=\"utf-8\">\
<title>Comparaison avant / après</title><style>{STYLE}</style>\n\
<h1>Comparaison avant / après</h1>\n<p>{} → {} · {} ans · {} mondes de chaque, même hasard</p>\n",
        escape(&asked.before.display().to_string()),
        escape(&asked.after.display().to_string()),
        asked.years,
        asked.seeds,
    );
    values(&mut page, &shown, before, after);
    acts(&mut page, asked, before, after);
    page
}

fn values(page: &mut String, shown: &BTreeSet<usize>, before: &Measures, after: &Measures) {
    page.push_str("<h2>Valeurs</h2>\n<table><tr><th>Qui</th><th>Valeur</th>");
    for year in shown {
        let _ = write!(page, "<th>Moyenne an {year}</th>");
    }
    page.push_str("<th>Plus bas</th><th>Plus haut</th><th>Cause principale (après)</th></tr>\n");
    let keys: BTreeSet<_> = before.values.keys().chain(after.values.keys()).collect();
    for key in keys {
        let (old, new) = (before.values.get(key), after.values.get(key));
        // A value that never moves and is the same on both sides says nothing.
        if old == new && old.is_some_and(|series| series.lowest == series.highest) {
            continue;
        }
        let _ = write!(
            page,
            "<tr><td>{}</td><td>{}</td>",
            escape(&key.0),
            escape(&key.1)
        );
        for &year in shown {
            cell(page, old, new, |series| series.average(year));
        }
        cell(page, old, new, |series| Some(series.lowest));
        cell(page, old, new, |series| Some(series.highest));
        let cause = new.and_then(Series::main_cause).unwrap_or("—");
        let _ = writeln!(page, "<td>{}</td></tr>", escape(cause));
    }
    page.push_str("</table>\n");
}

fn cell(
    page: &mut String,
    before: Option<&Series>,
    after: Option<&Series>,
    read: impl Fn(&Series) -> Option<i64>,
) {
    let points = |series: Option<&Series>| {
        series.and_then(&read).map_or("—".to_owned(), |value| {
            // Rounded to the nearest point.
            (value + 500).div_euclid(1_000).to_string()
        })
    };
    let _ = write!(
        page,
        "<td>{} → <b>{}</b></td>",
        points(before),
        points(after)
    );
}

fn acts(page: &mut String, asked: &Asked<'_>, before: &Measures, after: &Measures) {
    page.push_str(
        "<h2>Actes par an</h2>\n<table><tr><th>Qui</th><th>Acte</th><th>Par an</th></tr>\n",
    );
    let years = u64::from(asked.years) * u64::from(asked.seeds);
    let keys: BTreeSet<_> = before.acts.keys().chain(after.acts.keys()).collect();
    for key in keys {
        let a_year = |measures: &Measures| {
            let times = measures.acts.get(key).copied().unwrap_or(0);
            // In tenths, rounded, so that an act every other year still shows.
            let tenths = (times * 10 + years / 2).checked_div(years).unwrap_or(0);
            format!("{},{}", tenths / 10, tenths % 10)
        };
        let _ = writeln!(
            page,
            "<tr><td>{}</td><td>{}</td><td>{} → <b>{}</b></td></tr>",
            escape(&key.0),
            escape(&key.1),
            a_year(before),
            a_year(after)
        );
    }
    page.push_str("</table>\n</html>\n");
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests;
