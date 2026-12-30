mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;

use common::running::{answer, ask, marks, report, run, word_at, Marked};

struct Seen {
    name: &'static str,
    language: &'static str,
    file: String,
    open: bool,
    dead: Vec<&'static str>,
    by_text: Vec<&'static str>,
    guessed: Vec<&'static str>,
    implicit: Vec<&'static str>,
    source: &'static str,
    dir: tempfile::TempDir,
    calls: BTreeSet<(String, String)>,
}

fn helper(language: &str) -> &'static str {
    match language {
        "py" => include_str!("fixtures/analysis/seen/py.txt"),
        "ts" => include_str!("fixtures/analysis/seen/ts.txt"),
        "java" => include_str!("fixtures/analysis/seen/java.txt"),
        _ => "",
    }
}

fn observe(entry: &'static str) -> Seen {
    let (title, source) = entry.split_once('\n').unwrap();
    let mut title = title.split(" | ");
    let (expect, name) = (title.next().unwrap(), title.next().unwrap());
    let notes: Vec<&str> = title.collect();
    let listed = |label: &str| -> Vec<&'static str> {
        notes
            .iter()
            .find_map(|note| note.strip_prefix(label))
            .map(|names| names.split(',').collect())
            .unwrap_or_default()
    };
    let (dead, by_text) = (listed("dead: "), listed("by text: "));
    let (guessed, implicit) = (listed("guessed: "), listed("implicit: "));
    let language = name.split(':').next().unwrap();
    let file = match language {
        "java" => "Main.java".to_owned(),
        "go" => "main.go".to_owned(),
        other => format!("a.{other}"),
    };
    let dir = tempfile::tempdir().unwrap();
    for (n, part) in source.split("\n=== ").enumerate() {
        let (path, text) = match n {
            0 => (file.as_str(), part),
            _ => part.split_once('\n').unwrap(),
        };
        let text =
            text.replacen("#seen\n", helper(language), 1)
                .replacen("//seen\n", helper(language), 1);
        std::fs::write(dir.path().join(path), text).unwrap();
    }
    if language == "go" {
        let helper = include_str!("fixtures/analysis/seen/go.txt");
        std::fs::write(dir.path().join("seen.go"), helper).unwrap();
        std::fs::write(
            dir.path().join("go.mod"),
            "module example.com/m\n\ngo 1.21\n",
        )
        .unwrap();
    }
    let printed = run(dir.path(), language, &file).unwrap_or_else(|problem| panic!("{problem}"));
    let calls = calls_in(&printed);
    assert!(!calls.is_empty(), "{name}: the program reported no calls");
    Seen {
        name,
        language,
        file,
        open: match expect {
            "edges" => false,
            "open" => true,
            other => panic!("no expectation named {other}"),
        },
        dead,
        by_text,
        guessed,
        implicit,
        source,
        dir,
        calls,
    }
}

fn calls_in(printed: &str) -> BTreeSet<(String, String)> {
    printed
        .lines()
        .filter_map(|line| line.strip_prefix("CALL "))
        .filter_map(|pair| pair.split_once(' '))
        .map(|(caller, callee)| (caller.to_owned(), callee.to_owned()))
        .collect()
}

fn all() -> Option<&'static [Seen]> {
    static SEEN: OnceLock<Option<Vec<Seen>>> = OnceLock::new();
    SEEN.get_or_init(|| {
        let missing: Vec<String> = [
            ("python3", "--version"),
            ("node", "--version"),
            ("go", "version"),
            ("java", "--version"),
            ("rustc", "--version"),
        ]
        .iter()
        .filter(|(program, flag)| {
            !Command::new(program)
                .arg(flag)
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(|(program, _)| program.to_string())
        .collect();
        common::require_on_ci("analysis behavior", &missing);
        if !missing.is_empty() {
            eprintln!("analysis behavior skipped: {missing:?} absent");
            return None;
        }
        let text = include_str!("fixtures/analysis/calls.txt");
        Some(text.split("##### ").skip(1).map(observe).collect())
    })
    .as_deref()
}

fn bare(name: &Value) -> &str {
    let name = name.as_str().unwrap_or_default();
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

fn missed_calls(seen: &Seen) -> Option<String> {
    let graph = answer(seen.dir.path(), &["graph"]);
    let ids = |wanted: &str| -> Vec<&Value> {
        graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|node| bare(&node["name"]) == wanted)
            .map(|node| &node["id"])
            .collect()
    };
    let (mut missing, mut silent) = (Vec::new(), Vec::new());
    for (caller, callee) in &seen.calls {
        let (from, to) = (ids(caller), ids(callee));
        let unlisted = |name: &str, ids: &[&Value]| {
            let function = names_in(seen.source, name) && !names_a_type(seen.source, name);
            ids.is_empty() && name != "seen" && function
        };
        if unlisted(caller, &from) || unlisted(callee, &to) {
            missing.push(format!("{caller} > {callee} (no node)"));
            silent.push(format!("{caller} > {callee} (no node)"));
            continue;
        }
        if to.is_empty() || caller == "<runtime>" {
            continue;
        }
        if from.is_empty() {
            let outside = graph["file_scope"].as_array().unwrap().iter();
            let listed = outside
                .filter(|call| to.contains(&&call["callee"]) || bare(&call["name"]) == callee)
                .count();
            if listed == 0 {
                missing.push(format!("{caller} > {callee} (outside any function)"));
                silent.push(format!("{caller} > {callee} (outside any function)"));
            }
            continue;
        }
        let has = |list: &str, start: &str, end: Option<&str>| {
            graph[list].as_array().unwrap().iter().any(|edge| {
                from.contains(&&edge[start]) && end.is_none_or(|end| to.contains(&&edge[end]))
            })
        };
        if has("edges", "from", Some("to")) {
            continue;
        }
        missing.push(format!("{caller} > {callee}"));
        let indirect = graph["nodes"].as_array().unwrap().iter().any(|node| {
            to.contains(&&node["id"]) && node["called_indirectly"] == Value::Bool(true)
        });
        if !has("unresolved", "caller", None) && !indirect {
            silent.push(format!("{caller} > {callee}"));
        }
    }
    let name = seen.name;
    match (seen.open, missing.is_empty(), silent.is_empty()) {
        (false, true, _) | (true, false, true) => None,
        (false, false, _) => Some(format!("{name}: MISSED {missing:?}\n{graph:#}")),
        (true, true, _) => Some(format!("{name}: every call resolved; expect edges")),
        (true, false, false) => Some(format!(
            "{name}: MISSED {silent:?} and reports nothing open there\n{graph:#}"
        )),
    }
}

fn wrongly_listed(seen: &Seen, listed: &Value, what: &str) -> Option<String> {
    let listed: BTreeSet<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|item| bare(&item["name"]))
        .collect();
    let ran: Vec<&str> = seen
        .calls
        .iter()
        .flat_map(|(caller, callee)| [caller.as_str(), callee.as_str()])
        .filter(|name| listed.contains(name))
        .collect();
    let overlooked: Vec<_> = seen
        .dead
        .iter()
        .filter(|name| !listed.contains(*name))
        .collect();
    let name = seen.name;
    if !ran.is_empty() {
        return Some(format!("{name}: {ran:?} ran, and fr calls it {what}"));
    }
    (!overlooked.is_empty())
        .then(|| format!("{name}: {overlooked:?} never runs, and fr does not call it {what}"))
}

fn names_a_type(source: &str, name: &str) -> bool {
    let keywords = [
        "class ",
        "struct ",
        "interface ",
        "enum ",
        "trait ",
        "type ",
    ];
    let mut declared = keywords.iter().map(|keyword| format!("{keyword}{name}"));
    declared.any(|declared| {
        let mut lines = source.lines();
        lines.any(|line| (0..line.len()).any(|at| word_at(line, at, &declared)))
    })
}

fn names_in(source: &str, name: &str) -> bool {
    let mut lines = source.lines();
    lines.any(|line| (0..line.len()).any(|at| word_at(line, at, name)))
}

fn plain_functions<'a>(
    seen: &'a Seen,
    graph: &'a Value,
) -> Result<Vec<(&'a str, &'a Value)>, String> {
    let nodes = graph["nodes"].as_array().unwrap();
    let special = ["main", "init", "new", "seen"];
    let ran: BTreeSet<&str> = seen
        .calls
        .iter()
        .flat_map(|(caller, callee)| [caller.as_str(), callee.as_str()])
        .filter(|name| !special.contains(name) && !name.starts_with('_'))
        .filter(|name| !seen.implicit.contains(name) && names_in(seen.source, name))
        .filter(|name| !names_a_type(seen.source, name))
        .collect();
    let mut found = Vec::new();
    for name in ran {
        let mut named = nodes.iter().filter(|node| bare(&node["name"]) == name);
        match (named.next(), named.next()) {
            (Some(node), None) => found.push((name, node)),
            (Some(_), Some(_)) => {}
            (None, _) => {
                return Err(format!(
                    "{}: {name} ran, and the graph has no node for it",
                    seen.name
                ))
            }
        }
    }
    Ok(found)
}

fn copy_renamed(
    root: &Path,
    from: &Path,
    to: &Path,
    places: &BTreeSet<(String, usize, usize)>,
    name: &str,
    renamed: &str,
) {
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let inner = path.strip_prefix(root).unwrap();
        if path.is_dir() {
            std::fs::create_dir_all(to.join(inner)).unwrap();
            copy_renamed(root, &path, to, places, name, renamed);
            continue;
        }
        let file = inner.to_string_lossy();
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        for (_, on, at) in places.iter().rev().filter(|place| place.0 == file) {
            lines[on - 1].replace_range(*at..at + name.len(), renamed);
        }
        std::fs::write(to.join(inner), lines.join("\n") + "\n").unwrap();
    }
}

fn missed_references(seen: &Seen) -> Vec<String> {
    let root = seen.dir.path().canonicalize().unwrap();
    let graph = answer(&root, &["graph"]);
    let mut failures = Vec::new();
    let subjects = match plain_functions(seen, &graph) {
        Ok(subjects) => subjects,
        Err(problem) => return vec![problem],
    };
    for (name, node) in subjects {
        if seen.by_text.contains(&name) {
            continue;
        }
        let refs = match ask(&root, &["refs", name]) {
            Ok(refs) => refs,
            Err(problem) => {
                failures.push(format!("{}: refs {name}: {problem}", seen.name));
                continue;
            }
        };
        let mut places: BTreeSet<(String, usize, usize)> = BTreeSet::new();
        let text_of = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
        let declared_in = node["file"].as_str().unwrap().to_owned();
        let declared_on = node["line"].as_u64().unwrap() as usize;
        let text = text_of(&declared_in);
        let line = text.lines().nth(declared_on - 1).unwrap_or_default();
        match (0..line.len()).find(|at| word_at(line, *at, name)) {
            Some(at) => places.insert((declared_in, declared_on, at)),
            None => {
                failures.push(format!(
                    "{}: {name} is not on line {declared_on}",
                    seen.name
                ));
                continue;
            }
        };
        let mut elsewhere = Vec::new();
        let mut guesses = Vec::new();
        for found in refs["references"].as_array().unwrap() {
            let file = Path::new(found["file"].as_str().unwrap());
            let file = file.strip_prefix(&root).unwrap_or(file);
            let file = file.to_string_lossy().into_owned();
            let on = found["line"].as_u64().unwrap() as usize;
            let col = found["col"].as_u64().unwrap() as usize;
            let text = text_of(&file);
            let line = text.lines().nth(on - 1).unwrap_or_default();
            if col >= 1 && word_at(line, col - 1, name) && found["rewritable"] != true {
                guesses.push((file, on, col - 1));
            } else if col >= 1 && word_at(line, col - 1, name) {
                places.insert((file, on, col - 1));
            } else {
                elsewhere.push(format!("{file}:{on}:{col} `{line}`"));
            }
        }
        let renamed = format!("{name}Zz");
        let attempt = |places: &BTreeSet<(String, usize, usize)>| {
            let copy = tempfile::tempdir().unwrap();
            copy_renamed(&root, &root, copy.path(), places, name, &renamed);
            run(copy.path(), seen.language, &seen.file)
                .map(|printed| calls_in(&printed.replace(&renamed, name)))
        };
        let mut after = attempt(&places);
        if after.as_ref() != Ok(&seen.calls) && !seen.guessed.contains(&name) {
            let shown: Vec<String> = guesses
                .iter()
                .map(|(file, on, _)| {
                    let text = text_of(file);
                    format!("{file}:{on} `{}`", text.lines().nth(on - 1).unwrap().trim())
                })
                .collect();
            failures.push(format!(
                "{}: {name} needs references that fr only guesses at\n{shown:?}\n{after:?}",
                seen.name
            ));
            continue;
        }
        let mut with_guesses = places.clone();
        with_guesses.extend(guesses.iter().cloned());
        for left_out in std::iter::once(None).chain(guesses.iter().map(Some)) {
            if after.as_ref() == Ok(&seen.calls) {
                break;
            }
            let mut tried = with_guesses.clone();
            if let Some(guess) = left_out {
                tried.remove(guess);
            }
            after = attempt(&tried);
        }
        if after.as_ref() != Ok(&seen.calls) {
            failures.push(format!(
                "{}: renaming {name} at its {} references changes the program\n\
                 places {places:?}\nguesses {guesses:?}\nnot the name {elsewhere:?}\n{after:?}",
                seen.name,
                places.len() - 1
            ));
        }
    }
    failures
}

fn missed_callers(seen: &Seen) -> Vec<String> {
    let graph = answer(seen.dir.path(), &["graph"]);
    let known: BTreeSet<&str> = match plain_functions(seen, &graph) {
        Ok(subjects) => subjects.into_iter().map(|f| f.0).collect(),
        Err(problem) => return vec![problem],
    };
    let mut failures = Vec::new();
    for target in &known {
        let mut above: BTreeSet<&str> = BTreeSet::new();
        let mut next = vec![*target];
        while let Some(name) = next.pop() {
            for (caller, callee) in &seen.calls {
                if callee == name && caller != target && above.insert(caller.as_str()) {
                    next.push(caller);
                }
            }
        }
        above.retain(|name| known.contains(name));
        if above.is_empty() {
            continue;
        }
        let impact = match ask(
            seen.dir.path(),
            &["impact", *target, "--caller-depth", "20"],
        ) {
            Ok(impact) => impact,
            Err(problem) => {
                failures.push(format!("{}: impact {target}: {problem}", seen.name));
                continue;
            }
        };
        let listed: BTreeSet<&str> = impact["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["kind"] == "caller")
            .filter_map(|item| item["detail"].as_str()?.split(" calls it").next())
            .map(|name| name.rsplit(['.', ':']).next().unwrap_or(name))
            .collect();
        let missing: Vec<_> = above.difference(&listed).collect();
        if !missing.is_empty() {
            failures.push(format!(
                "{}: changing {target} reaches {missing:?}, and fr impact leaves them out\n{impact:#}",
                seen.name
            ));
        }
    }
    failures
}

#[test]
fn every_reference_is_found() {
    let Some(seen) = all() else { return };
    report(
        seen.iter().flat_map(missed_references).collect(),
        seen.len(),
    );
}

#[test]
fn every_caller_that_ran_is_in_the_impact() {
    let Some(seen) = all() else { return };
    let closed = seen.iter().filter(|seen| !seen.open);
    report(closed.flat_map(missed_callers).collect(), seen.len());
}

#[test]
fn the_call_graph_has_every_call_that_ran() {
    let Some(seen) = all() else { return };
    report(seen.iter().filter_map(missed_calls).collect(), seen.len());
}

#[test]
fn nothing_that_ran_is_called_unused() {
    let Some(seen) = all() else { return };
    let failure = |seen: &Seen| {
        let listed = answer(seen.dir.path(), &["unused"]);
        wrongly_listed(seen, &listed["unused"], "unused")
    };
    report(seen.iter().filter_map(failure).collect(), seen.len());
}

#[test]
fn nothing_that_ran_is_called_unreachable() {
    let Some(seen) = all() else { return };
    let failure = |seen: &Seen| {
        let listed = answer(seen.dir.path(), &["entrypoints", "--unreachable"]);
        wrongly_listed(seen, &listed, "unreachable")
    };
    report(seen.iter().filter_map(failure).collect(), seen.len());
}

fn printed_values(dir: &Path, language: &str, file: &str) -> Vec<(String, String)> {
    if language == "go" {
        let module = "module example.com/m\n\ngo 1.21\n";
        std::fs::write(dir.join("go.mod"), module).unwrap();
    }
    run(dir, language, file)
        .unwrap_or_else(|problem| panic!("{problem}"))
        .lines()
        .filter_map(|line| line.strip_prefix("OUT "))
        .filter_map(|rest| rest.split_once(' '))
        .map(|(label, value)| (label.to_owned(), value.to_owned()))
        .collect()
}

fn says_open(answer: &Value) -> bool {
    let stops = answer["stops"].as_array().unwrap().iter();
    let mut reasons = stops.filter_map(|stop| stop["reason"].as_str());
    reasons.any(|reason| !reason.starts_with("origin:"))
}

fn missed_flow(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let (title, may_stop) = match title.strip_suffix(" | open") {
        Some(title) => (title, true),
        None => (title, false),
    };
    let language = title.split(':').next().unwrap();
    let file = match language {
        "java" => "Main.java".to_owned(),
        "go" => "main.go".to_owned(),
        other => format!("a.{other}"),
    };
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut main = String::new();
    for (n, part) in source.split("\n=== ").enumerate() {
        let (path, text) = match n {
            0 => (file.as_str(), part),
            _ => part.split_once('\n').unwrap(),
        };
        let other: Vec<String> = text
            .lines()
            .map(|line| match line.contains("src src") {
                true => line.replacen('7', "8", 1),
                false => line.to_owned(),
            })
            .collect();
        std::fs::write(first.path().join(path), text).unwrap();
        std::fs::write(second.path().join(path), other.join("\n") + "\n").unwrap();
        if n == 0 {
            main = text.to_owned();
        }
    }
    let before = printed_values(first.path(), language, &file);
    let after = printed_values(second.path(), language, &file);
    let changed: Vec<&str> = before
        .iter()
        .filter(|pair| !after.contains(*pair))
        .map(|pair| pair.0.as_str())
        .collect();
    assert!(!changed.is_empty(), "{title}: the source changes no output");

    let root = first.path().canonicalize().unwrap();
    let marks = marks(&main);
    let place =
        |mark: &Marked| format!("{}:{}:{}", root.join(&file).display(), mark.line, mark.col);
    let source = marks.iter().find(|mark| mark.label == "src").unwrap();
    let lines = |answer: &Value| -> BTreeSet<u64> {
        let steps = answer["steps"].as_array().unwrap().iter();
        steps.filter_map(|step| step["line"].as_u64()).collect()
    };
    let mut failures = Vec::new();
    let mut ask_flow = |direction: &str, from: &Marked, to: &Marked| {
        let from = place(from);
        match ask(&root, &["flow", direction, from.as_str(), "--depth", "20"]) {
            Ok(answer) if lines(&answer).contains(&(to.line as u64)) => {}
            Ok(answer) if may_stop && says_open(&answer) => {}
            Ok(answer) => failures.push(format!(
                "{title}: flow {direction} from line {} does not reach line {}\n{answer:#}",
                from.rsplit(':').nth(1).unwrap(),
                to.line
            )),
            Err(problem) => failures.push(format!("{title}: flow {direction} {from}: {problem}")),
        }
    };
    for mark in marks
        .iter()
        .filter(|mark| changed.contains(&mark.label.as_str()))
    {
        ask_flow("fwd", source, mark);
        ask_flow("back", mark, source);
    }
    failures
}

#[test]
fn flow_reaches_every_value_the_source_changes() {
    if all().is_none() {
        return;
    }
    let cases: Vec<&str> = include_str!("fixtures/analysis/flow.txt")
        .split("##### ")
        .skip(1)
        .collect();
    report(
        cases.iter().copied().flat_map(missed_flow).collect(),
        cases.len(),
    );
}

fn renamed(text: &str, from: &str, to: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(from) {
        let end = at + from.len();
        let whole = !rest[..at].ends_with(word) && !rest[end..].starts_with(word);
        out.push_str(&rest[..at]);
        out.push_str(if whole { to } else { from });
        rest = &rest[end..];
    }
    out + rest
}

fn written_files(source: &str, only: &str) -> Vec<(String, String)> {
    if !source.starts_with("@@@ ") {
        return vec![(only.to_owned(), source.to_owned())];
    }
    let whole = format!("\n{source}");
    let parts = whole.split("\n@@@ ").skip(1);
    let named = parts.map(|part| part.split_once('\n').unwrap());
    named
        .map(|(name, text)| (name.to_owned(), format!("{text}\n")))
        .collect()
}

fn shared_definition(language: &str, home: &str, ours: &str, theirs: &str) -> Option<String> {
    let module = home.rsplit_once('.').unwrap().0;
    match language {
        "py" => Some(format!("from {module} import {ours} as {theirs}")),
        "ts" => Some(format!(
            "import {{ {ours} as {theirs} }} from \"./{home}\";"
        )),
        "rs" => Some(format!("pub use crate::{module}::{ours} as {theirs};")),
        _ => None,
    }
}

fn wrong_copies(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let fields: Vec<&str> = title.split(" | ").collect();
    let count = |at: usize| fields[at].parse::<usize>().unwrap();
    let (exact, structural) = (count(0), count(1));
    let shares = fields.len() == 4;
    let name = fields[fields.len() - 1];
    let language = name.split(':').next().unwrap();
    let only = match language {
        "java" => "Main.java".to_owned(),
        "go" => "main.go".to_owned(),
        other => format!("a.{other}"),
    };
    let files = written_files(source, &only);
    let start = files.last().unwrap().0.clone();
    let printed_by = |files: &[(String, String)]| {
        let dir = tempfile::tempdir().unwrap();
        for (file, text) in files {
            std::fs::write(dir.path().join(file), text).unwrap();
        }
        if language == "go" {
            let module = "module example.com/m\n\ngo 1.21\n";
            std::fs::write(dir.path().join("go.mod"), module).unwrap();
        }
        (run(dir.path(), language, &start), dir)
    };
    let (printed, dir) = printed_by(&files);
    let printed = printed.unwrap_or_else(|problem| panic!("{name}: {problem}"));
    let root = dir.path().canonicalize().unwrap();
    let found = |extra: &[&str]| {
        let command = [&["duplicates", "--min-tokens", "20"][..], extra].concat();
        answer(&root, &command).as_array().unwrap().clone()
    };
    let (copies, shapes) = (found(&["--exact"]), found(&[]));
    let mut failures = Vec::new();
    for (what, classes, expected) in [
        ("exact", &copies, exact),
        ("structural", &shapes, structural),
    ] {
        if classes.len() != expected {
            failures.push(format!(
                "{name}: {} {what} duplicates, expected {expected}\n{classes:#?}",
                classes.len()
            ));
        }
    }
    let bytes = |instance: &Value, end: &str| instance["span"][end].as_u64().unwrap() as usize;
    let home = |instance: &Value| {
        let path = Path::new(instance["file"].as_str().unwrap());
        let known = path.file_name().unwrap().to_str().unwrap();
        files.iter().position(|(file, _)| file == known).unwrap()
    };
    let piece = |instance: &Value| {
        &files[home(instance)].1[bytes(instance, "start")..bytes(instance, "end")]
    };
    let with = |other: &Value, stand_in: &str| {
        let mut changed = files.clone();
        let text = &mut changed[home(other)].1;
        text.replace_range(bytes(other, "start")..bytes(other, "end"), stand_in);
        let (after, _dir) = printed_by(&changed);
        (
            after.as_ref() == Ok(&printed),
            format!("{changed:#?}\n{after:?}"),
        )
    };
    let mut shared = 0;
    for (class, exact) in copies
        .iter()
        .map(|class| (class, true))
        .chain(shapes.iter().map(|class| (class, false)))
    {
        let relation = class["relation"].as_str().unwrap();
        let apart = class["apart"].as_array().map_or(0, Vec::len);
        if exact && relation != "identical" {
            failures.push(format!("{name}: the report calls an exact copy {relation}"));
        }
        let (first, others) = class["instances"]
            .as_array()
            .unwrap()
            .split_first()
            .unwrap();
        for other in others {
            let names = first["name"].as_str().zip(other["name"].as_str());
            let stand_in = match names {
                Some((ours, theirs)) => renamed(piece(first), ours, theirs),
                None => piece(first).to_owned(),
            };
            let (same, shown) = with(other, &stand_in);
            if same != (relation != "shape") {
                failures.push(format!(
                    "{name}: the report calls the copies {relation}, and the first {} for its twin\n{shown}",
                    if same { "can stand in" } else { "cannot stand in" },
                ));
            }
            let one = names
                .filter(|_| home(first) != home(other))
                .and_then(|names| {
                    shared_definition(language, &files[home(first)].0, names.0, names.1)
                });
            let Some(one) = one else {
                continue;
            };
            shared += 1;
            let (same, shown) = with(other, &one);
            if same != (relation != "shape" && apart == 0) {
                failures.push(format!(
                    "{name}: the report calls the copies {relation} with {apart} names apart, and one definition {} both\n{shown}",
                    if same { "serves" } else { "cannot serve" },
                ));
            }
        }
    }
    if shares && shared == 0 {
        failures.push(format!("{name}: no copy gave way to one shared definition"));
    }
    failures
}

#[test]
fn an_exact_copy_can_stand_in_for_its_twin() {
    if all().is_none() {
        return;
    }
    let cases: Vec<&str> = include_str!("fixtures/analysis/copies.txt")
        .split("##### ")
        .skip(1)
        .collect();
    report(
        cases.iter().copied().flat_map(wrong_copies).collect(),
        cases.len(),
    );
}

fn plain_type(written: &str) -> String {
    let lower = written.trim().to_lowercase().replace("main.", "");
    if lower.ends_with("[]") {
        return "array".to_owned();
    }
    let cut = lower
        .find(['[', '<'])
        .filter(|at| *at > 0)
        .unwrap_or(lower.len());
    let (sigil, rest) = match lower[..cut].strip_prefix('&') {
        Some(rest) => ("&", rest),
        None => ("", &lower[..cut]),
    };
    let last = rest.rsplit("::").next().unwrap_or(rest);
    let known = match last {
        "integer" => "int",
        "character" => "char",
        "rune" => "int32",
        "byte" => "uint8",
        "none" => "nonetype",
        other => other,
    };
    format!("{sigil}{known}")
}

fn wrong_types(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let language = title.split(':').next().unwrap();
    let file = match language {
        "java" => "Main.java".to_owned(),
        "go" => "main.go".to_owned(),
        other => format!("a.{other}"),
    };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(&file), source).unwrap();
    let root = dir.path().canonicalize().unwrap();
    if language == "go" {
        let module = "module example.com/m\n\ngo 1.21\n";
        std::fs::write(root.join("go.mod"), module).unwrap();
    }
    let printed = run(&root, language, &file).unwrap_or_else(|problem| panic!("{problem}"));
    let at_run_time = |label: &str| -> String {
        let lines = printed
            .lines()
            .filter_map(|line| line.strip_prefix("TYPE "));
        let mut found = lines.filter_map(|rest| rest.split_once(' '));
        let value = found.find(|pair| pair.0 == label).unwrap().1;
        plain_type(value)
    };
    let mut failures = Vec::new();
    for mark in marks(source) {
        let label = mark.label.trim_end_matches('?');
        let place = format!("{}:{}:{}", root.join(&file).display(), mark.line, mark.col);
        let answer = match ask(&root, &["type", place.as_str()]) {
            Ok(answer) => answer,
            Err(problem) => {
                failures.push(format!("{title} {label}: {problem}"));
                continue;
            }
        };
        let stated = answer["declared"]
            .as_str()
            .or(answer["inferred"]["type"].as_str());
        let real = at_run_time(label);
        match stated {
            Some(stated) if plain_type(stated) == real => {}
            Some(stated) => {
                failures.push(format!("{title} {label}: fr says {stated}, it is {real}"))
            }
            None if mark.label.ends_with('?') => {}
            None => failures.push(format!("{title} {label}: fr gives no type, it is {real}")),
        }
    }
    failures
}

#[test]
fn every_stated_type_is_the_type_at_run_time() {
    if all().is_none() {
        return;
    }
    let cases: Vec<&str> = include_str!("fixtures/analysis/types.txt")
        .split("##### ")
        .skip(1)
        .collect();
    report(
        cases.iter().copied().flat_map(wrong_types).collect(),
        cases.len(),
    );
}
