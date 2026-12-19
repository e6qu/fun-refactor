mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::Value;

struct Seen {
    name: &'static str,
    open: bool,
    dead: Vec<&'static str>,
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

fn output(command: &mut Command) -> String {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "still running after a minute");
        std::thread::sleep(Duration::from_millis(10));
    }
    let done = child.wait_with_output().unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8_lossy(&done.stdout).into_owned()
}

fn run(dir: &Path, language: &str, file: &str) -> String {
    let program = dir.join("built-program");
    let build = |compiler: &str, args: &[&str], target: &str| {
        output(
            Command::new(compiler)
                .args(args)
                .arg("-o")
                .arg(&program)
                .arg(target)
                .current_dir(dir),
        );
        let printed = output(Command::new(&program).current_dir(dir));
        std::fs::remove_file(&program).unwrap();
        printed
    };
    match language {
        "py" => output(
            Command::new("python3")
                .arg(file)
                .env("PYTHONDONTWRITEBYTECODE", "1")
                .current_dir(dir),
        ),
        "ts" => output(Command::new("node").arg(file).current_dir(dir)),
        "java" => output(Command::new("java").arg(file).current_dir(dir)),
        "go" => build("go", &["build"], "."),
        "rs" => build("rustc", &["--edition", "2021", "-A", "warnings"], file),
        other => panic!("no runtime for {other}"),
    }
}

fn observe(entry: &'static str) -> Seen {
    let (title, source) = entry.split_once('\n').unwrap();
    let mut title = title.split(" | ");
    let (expect, name) = (title.next().unwrap(), title.next().unwrap());
    let dead = title
        .next()
        .and_then(|rest| rest.strip_prefix("dead: "))
        .map(|names| names.split(',').collect())
        .unwrap_or_default();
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
    let calls: BTreeSet<_> = run(dir.path(), language, &file)
        .lines()
        .filter_map(|line| line.strip_prefix("CALL "))
        .filter_map(|pair| pair.split_once(' '))
        .map(|(caller, callee)| (caller.to_owned(), callee.to_owned()))
        .collect();
    assert!(!calls.is_empty(), "{name}: the program reported no calls");
    Seen {
        name,
        open: match expect {
            "edges" => false,
            "open" => true,
            other => panic!("no expectation named {other}"),
        },
        dead,
        dir,
        calls,
    }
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

fn answer(dir: &Path, command: &[&str]) -> Value {
    let done = Command::new(env!("CARGO_BIN_EXE_fr"))
        .args(["--no-cache", "--json", "-C"])
        .arg(dir)
        .args(command)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "fr {command:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    serde_json::from_slice(&done.stdout).unwrap()
}

fn bare(name: &Value) -> &str {
    let name = name.as_str().unwrap_or_default();
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

fn report(failures: Vec<String>, total: usize) {
    assert!(
        failures.is_empty(),
        "{} of {total} cases failed\n\n{}",
        failures.len(),
        failures.join("\n----\n")
    );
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
        if from.is_empty() || to.is_empty() {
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
