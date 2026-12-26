#![cfg(unix)]

mod common;

use common::running::{ask, report, run};
use std::process::Command;

const MODULE: &str = "module example.com/m\n\ngo 1.21\n";

fn file(language: &str) -> &'static str {
    match language {
        "py" => "a.py",
        "ts" => "a.ts",
        "rs" => "a.rs",
        "go" => "main.go",
        "java" => "Main.java",
        other => panic!("no language named {other}"),
    }
}

fn name(language: &str) -> &'static str {
    match language {
        "py" => "python",
        "ts" => "typescript",
        "rs" => "rust",
        "go" => "go",
        "java" => "java",
        other => panic!("no language named {other}"),
    }
}

fn differences(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let (title, may_stop) = match title.strip_suffix(" | open") {
        Some(title) => (title, true),
        None => (title, false),
    };
    let (title, limit) = match title.strip_suffix(" | limit") {
        Some(title) => (title, true),
        None => (title, false),
    };
    let (title, stated) = match title.strip_suffix(" | stated") {
        Some(title) => (title, true),
        None => (title, false),
    };
    let (pair, what) = title.split_once(": ").unwrap();
    let (from, targets) = pair.split_once(" -> ").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(root.join(file(from)), source).unwrap();
    if from == "go" {
        std::fs::write(root.join("go.mod"), MODULE).unwrap();
    }
    let expected = run(&root, from, file(from))
        .unwrap_or_else(|problem| panic!("{title}: the source does not run:\n{problem}"));
    assert!(
        !expected.trim().is_empty(),
        "{title}: the source prints nothing"
    );

    let mut failures = Vec::new();
    let mut stopped = 0;
    for to in targets.split(' ') {
        let case = format!("{from} -> {to}: {what}");
        let out = root.join(format!("out-{to}"));
        std::fs::create_dir_all(&out).unwrap();
        if to == "go" {
            std::fs::write(out.join("go.mod"), MODULE).unwrap();
        }
        let source = root.join(file(from));
        let written = out.join(file(to));
        let command = [
            "translate",
            source.to_str().unwrap(),
            name(to),
            "--write",
            "--out",
            written.to_str().unwrap(),
        ];
        let answer = match ask(&root, &command) {
            Ok(answer) => answer,
            Err(_) if may_stop => {
                stopped += 1;
                continue;
            }
            Err(problem) => {
                failures.push(format!("{case}: fr refused: {problem}"));
                continue;
            }
        };
        let count = |field: &str| answer[field].as_u64().unwrap();
        let carried =
            count("carried_verbatim") + count("printed_differently") + count("unchecked_forms");
        let computed = count("computed_differently");
        if stated != (computed > 0) {
            failures.push(format!(
                "{case}: {computed} power(s) reported as the target's own arithmetic"
            ));
            continue;
        }
        let notes = answer["notes"].as_array().unwrap();
        if may_stop && carried > 0 {
            stopped += 1;
            continue;
        }
        let text = std::fs::read_to_string(&written).unwrap_or_default();
        if carried > 0 {
            failures.push(format!(
                "{case}: {carried} construct(s) did not translate exactly: {notes:?}\n{text}"
            ));
            continue;
        }
        match run(&out, to, file(to)) {
            Ok(printed) if limit && printed.trim() == expected.trim() => failures.push(format!(
                "{case}: the output is equal now, so the limit mark must go"
            )),
            _ if limit => {}
            Ok(printed) if printed.trim() == expected.trim() => {}
            Ok(printed) => failures.push(format!(
                "{case}: PRINTS SOMETHING ELSE\n{text}\nsource:\n{expected}\ntranslation:\n{printed}"
            )),
            Err(problem) => failures.push(format!(
                "{case}: the translation does not run:\n{text}\n{problem}"
            )),
        }
    }
    if may_stop && stopped == 0 {
        failures.push(format!(
            "{title}: every target translates this exactly, so the open mark must go"
        ));
    }
    failures
}

#[test]
fn a_complete_translation_prints_what_its_source_prints() {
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
    common::require_on_ci("translation behavior", &missing);
    if !missing.is_empty() {
        eprintln!("translation behavior skipped: {missing:?} absent");
        return;
    }
    let cases: Vec<&str> = include_str!("fixtures/translation/programs.txt")
        .split("##### ")
        .skip(1)
        .collect();
    let total = cases
        .iter()
        .map(|case| case.split_once(':').unwrap().0.split(' ').count() - 2)
        .sum();
    report(cases.iter().copied().flat_map(differences).collect(), total);
}
