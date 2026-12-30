use crate::helm;
use crate::model::Symbol;
use crate::span::LineIndex;

pub(super) type Entry = (String, Option<Vec<String>>);

pub(super) fn entries(values: &str, path: &[String], supplied: bool) -> Vec<Entry> {
    let Ok(whole) = serde_yaml::from_str::<serde_yaml::Value>(values) else {
        return Vec::new();
    };
    let mut held = Some(&whole);
    for key in path {
        held = held.and_then(|held| held.get(key.as_str()));
    }
    let Some((last, before)) = path.split_last() else {
        return Vec::new();
    };
    let items = held.and_then(serde_yaml::Value::as_sequence);
    let items = items.map(Vec::as_slice).unwrap_or_default();
    let mut found = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let Some(name) = item.get("name").and_then(serde_yaml::Value::as_str) else {
            continue;
        };
        let mut place = before.to_vec();
        place.push(format!("{last}[{at}]"));
        place.push("value".to_owned());
        let stated = supplied && item.get("value").is_some();
        found.push((name.to_owned(), stated.then_some(place)));
    }
    found
}

fn column(action: &helm::Action, lines: &LineIndex, source: &str) -> usize {
    let text = &action.text;
    let stated = text.find("indent ").and_then(|at| {
        let rest = text[at + "indent ".len()..].chars();
        let digits: String = rest.take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    });
    stated.unwrap_or_else(|| lines.line_col(action.span.start, source).col - 1)
}

pub(super) fn under_env(
    keys: &[&Symbol],
    action: &helm::Action,
    lines: &LineIndex,
    source: &str,
) -> bool {
    let column = column(action, lines, source);
    let starts = |key: &&&Symbol| key.name_span.start;
    let before = keys.iter().filter(|key| starts(key) < action.span.start);
    let outer = before.filter(|key| lines.line_col(starts(key), source).col - 1 < column);
    let parent = outer.max_by_key(starts);
    parent.is_some_and(|key| key.name == "env")
}
