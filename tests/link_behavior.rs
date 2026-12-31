#![cfg(unix)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::Value;

use common::running::{ask, attempt, marks, report, run_with, Marked};

const NEXT: &str = "tests/migration-runtime/nextjs-framework";
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn ready() -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let next = Path::new(env!("CARGO_MANIFEST_DIR")).join(NEXT);
        let next = next.join("node_modules/.bin/next");
        let next = next.to_string_lossy().into_owned();
        let tools: [(&str, &[&str]); 9] = [
            ("python3", &["--version"]),
            ("python3", &["-c", "import fastapi"]),
            ("node", &["--version"]),
            ("go", &["version"]),
            ("java", &["--version"]),
            ("rustc", &["--version"]),
            ("terraform", &["version"]),
            ("helm", &["version", "--short"]),
            (next.as_str(), &["--version"]),
        ];
        let missing: Vec<String> = tools
            .iter()
            .filter(|(program, flags)| {
                !Command::new(program)
                    .args(*flags)
                    .output()
                    .is_ok_and(|o| o.status.success())
            })
            .map(|(program, flags)| format!("{program} {}", flags.join(" ")))
            .collect();
        common::require_on_ci("link behavior", &missing);
        if !missing.is_empty() {
            eprintln!("link behavior skipped: {missing:?} absent");
        }
        missing.is_empty()
    })
}

fn cases(text: &'static str) -> Vec<&'static str> {
    text.split("##### ").skip(1).collect()
}

fn files_of<'a>(source: &'a str, main: &'a str) -> Vec<(&'a str, &'a str)> {
    let named = |part: &'a str| part.split_once('\n').unwrap();
    match source.strip_prefix("=== ") {
        Some(rest) => rest.split("\n=== ").map(named).collect(),
        None => {
            let mut parts = source.split("\n=== ");
            let first = (main, parts.next().unwrap());
            std::iter::once(first).chain(parts.map(named)).collect()
        }
    }
}

fn lay_out(dir: &Path, files: &[(&str, &str)], change: bool) {
    for (path, text) in files {
        let lines: Vec<String> = text
            .lines()
            .map(|line| match change && line.contains("src src") {
                true => line.replacen('7', "8", 1),
                false => line.to_owned(),
            })
            .collect();
        let to = dir.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, lines.join("\n") + "\n").unwrap();
    }
}

fn chart_at(dir: &Path) {
    let chart = "apiVersion: v2\nname: app\nversion: 0.1.0\n";
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("Chart.yaml"), chart).unwrap();
}

fn console(dir: &Path, expression: &str) -> String {
    let script = format!("echo '{expression}' | terraform console");
    let mut command = Command::new("sh");
    command.args(["-c", &script]).current_dir(dir);
    command.env("CHECKPOINT_DISABLE", "1");
    attempt(&mut command)
        .unwrap_or_else(|problem| panic!("terraform console {expression}: {problem}"))
        .trim()
        .to_owned()
}

fn installed(dir: &Path) {
    let mut command = Command::new("terraform");
    command.args(["init", "-backend=false", "-input=false"]);
    command.env("CHECKPOINT_DISABLE", "1");
    attempt(command.current_dir(dir)).unwrap_or_else(|problem| panic!("terraform init: {problem}"));
}

fn rendered(chart: &Path, extra: &[&str]) -> String {
    let mut command = Command::new("helm");
    command.args(["template", "."]).args(extra);
    attempt(command.current_dir(chart)).unwrap_or_else(|problem| panic!("helm: {problem}"))
}

fn placed(files: &[(&str, &str)]) -> Vec<(String, Marked)> {
    let mut found = Vec::new();
    for (path, text) in files {
        found.extend(marks(text).into_iter().map(|mark| (path.to_string(), mark)));
    }
    found
}

fn values(kind: &str, dir: &Path, placed: &[(String, Marked)]) -> Vec<(String, String)> {
    if kind == "helm" {
        let labelled = |line: &str| {
            let (value, note) = line.rsplit_once('#')?;
            let label = note.split(' ').next()?;
            Some((label.to_owned(), value.trim().to_owned()))
        };
        return rendered(dir, &[]).lines().filter_map(labelled).collect();
    }
    let asked = placed.iter().filter(|(_, mark)| mark.label != "src");
    asked
        .map(|(file, mark)| {
            let expression = match kind {
                "tf" => format!("local.{}", mark.name),
                _ => format!("jsonencode(yamldecode(file(\"{file}\")).{})", mark.name),
            };
            (mark.label.clone(), console(dir, &expression))
        })
        .collect()
}

fn traced(
    root: &Path,
    direction: &str,
    file: &str,
    mark: &Marked,
    extra: &[String],
) -> Result<Value, String> {
    let place = format!("{}:{}:{}", root.join(file).display(), mark.line, mark.col);
    let mut command = vec!["flow", direction, place.as_str(), "--depth", "20"];
    command.extend(extra.iter().map(String::as_str));
    ask(root, &command)
}

fn reaches(answer: &Value, root: &Path, file: &str, line: usize) -> bool {
    let hops = answer["hops"].as_array().into_iter().flatten();
    let mut places = hops.filter(|hop| hop["line"].as_u64() == Some(line as u64));
    places.any(|hop| hop["file"].as_str().map(Path::new) == Some(root.join(file).as_path()))
}

fn main_file(kind: &str) -> &'static str {
    match kind {
        "tf" => "main.tf",
        "helm" => "values.yaml",
        "yaml" => "a.yaml",
        "py" => "a.py",
        "ts" => "a.ts",
        "go" => "main.go",
        "java" => "Main.java",
        "rs" => "a.rs",
        other => panic!("no file name for {other}"),
    }
}

fn wrong_origins(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let kind = title.split(':').next().unwrap();
    let files = files_of(source, main_file(kind));
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for (dir, change) in [(first.path(), false), (second.path(), true)] {
        lay_out(dir, &files, change);
        if kind == "helm" {
            chart_at(dir);
        }
        if kind == "tf" && source.contains("module \"") {
            installed(dir);
        }
    }
    let placed = placed(&files);
    let before = values(kind, first.path(), &placed);
    let after = values(kind, second.path(), &placed);
    let changed: BTreeSet<&str> = before
        .iter()
        .filter(|pair| !after.contains(pair))
        .map(|pair| pair.0.as_str())
        .collect();
    assert!(!changed.is_empty(), "{title}: the source changes nothing");

    let root = first.path().canonicalize().unwrap();
    let is_source = |mark: &Marked| mark.label == "src";
    let (from, source) = placed.iter().find(|(_, mark)| is_source(mark)).unwrap();
    let forward = match traced(&root, "fwd", from, source, &[]) {
        Ok(answer) => answer,
        Err(problem) => return vec![format!("{title}: flow fwd: {problem}")],
    };
    let mut failures = Vec::new();
    for (file, mark) in placed.iter().filter(|(_, mark)| !is_source(mark)) {
        let moved = changed.contains(mark.label.as_str());
        let listed = reaches(&forward, &root, file, mark.line);
        if moved != listed {
            failures.push(format!(
                "{title}: {file}:{} {} with the source, and flow fwd {} it\n{forward:#}",
                mark.line,
                if moved { "changes" } else { "stays" },
                if listed { "lists" } else { "omits" },
            ));
        }
        if !moved {
            continue;
        }
        match traced(&root, "back", file, mark, &[]) {
            Ok(answer) if reaches(&answer, &root, from, source.line) => {}
            Ok(answer) => failures.push(format!(
                "{title}: flow back from {file}:{} does not reach the source\n{answer:#}",
                mark.line
            )),
            Err(problem) => failures.push(format!(
                "{title}: flow back {file}:{}: {problem}",
                mark.line
            )),
        }
    }
    failures
}

#[test]
fn a_changed_setting_changes_what_its_consumers_get() {
    if !ready() {
        return;
    }
    let cases = cases(include_str!("fixtures/analysis/origins.txt"));
    report(
        cases.iter().copied().flat_map(wrong_origins).collect(),
        cases.len(),
    );
}

fn wrong_winners(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let (name, flags) = title.split_once(" | ").unwrap_or((title, ""));
    let kind = name.split(':').next().unwrap();
    let files = files_of(source, main_file(kind));
    let dir = tempfile::tempdir().unwrap();
    lay_out(dir.path(), &files, false);
    let root = dir.path().canonicalize().unwrap();
    let flags: Vec<&str> = flags.split_whitespace().collect();
    let placed = placed(&files);
    let (file, asked) = placed.iter().find(|(_, mark)| mark.label == "ask").unwrap();
    let plain = |text: &str| text.trim().trim_matches('"').to_owned();
    let wanted = match kind {
        "tf" => plain(&console(&root, &format!("var.{}", asked.name))),
        _ => {
            chart_at(&root);
            let text = rendered(&root, &flags);
            let line = text.lines().find(|line| line.contains("#out ")).unwrap();
            let value = line.rsplit_once('#').unwrap().0;
            plain(value.split_once(':').unwrap().1)
        }
    };
    let absolute = |flag: &&str| match root.join(flag).is_file() {
        true => root.join(flag).to_string_lossy().into_owned(),
        false => flag.to_string(),
    };
    let extra: Vec<String> = flags.iter().map(absolute).collect();
    let answer = match traced(&root, "back", file, asked, &extra) {
        Ok(answer) => answer,
        Err(problem) => return vec![format!("{name}: flow back: {problem}")],
    };
    let decisions = answer["decisions"].as_array().into_iter().flatten();
    let sources = decisions.flat_map(|decision| decision["sources"].as_array().unwrap());
    let winners: Vec<&str> = sources
        .filter(|source| source["wins"] == true)
        .filter_map(|source| source["text"].as_str())
        .collect();
    match winners.as_slice() {
        [winner] if winner.contains(&wanted) => Vec::new(),
        _ => vec![format!(
            "{name}: the tool itself gives {wanted}, and fr names {winners:?}\n{answer:#}"
        )],
    }
}

#[test]
fn the_source_named_as_winner_is_the_one_the_tool_uses() {
    if !ready() {
        return;
    }
    let cases = cases(include_str!("fixtures/analysis/winners.txt"));
    report(
        cases.iter().copied().flat_map(wrong_winners).collect(),
        cases.len(),
    );
}

fn settings(found: &Value, into: &mut Vec<(String, String)>) {
    let plain = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    match found {
        Value::Object(fields) => {
            let listed = fields.get("env").and_then(Value::as_array);
            for item in listed.into_iter().flatten() {
                into.push((plain(&item["name"]), plain(&item["value"])));
            }
            fields.values().for_each(|inner| settings(inner, into));
        }
        Value::Array(items) => items.iter().for_each(|inner| settings(inner, into)),
        _ => {}
    }
}

fn declared(chart: &Path, extra: &[&str]) -> Vec<(String, String)> {
    let oracle = "{{- $doc := include (print $.Template.BasePath \"/d.yaml\") . | fromYaml }}\n\
                  oracle: {{ $doc | toJson | quote }}\n";
    std::fs::write(chart.join("templates/zz.yaml"), oracle).unwrap();
    let text = rendered(chart, &[&["-s", "templates/zz.yaml"][..], extra].concat());
    let line = text.lines().find_map(|line| line.strip_prefix("oracle: "));
    let quoted: String = serde_json::from_str(line.unwrap()).unwrap();
    let mut found = Vec::new();
    settings(&serde_json::from_str(&quoted).unwrap(), &mut found);
    found
}

fn probing(chart: &Path, path: &[&str]) -> Vec<String> {
    if !path.iter().any(|part| part.contains('[')) {
        let set = format!("{}=probe-41", path.join("."));
        return vec!["--set-string".to_owned(), set];
    }
    let shown = "values: {{ .Values | toJson | quote }}\n";
    std::fs::write(chart.join("templates/zy.yaml"), shown).unwrap();
    let text = rendered(chart, &["-s", "templates/zy.yaml"]);
    let line = text.lines().find_map(|line| line.strip_prefix("values: "));
    let quoted: String = serde_json::from_str(line.unwrap()).unwrap();
    let mut values: Value = serde_json::from_str(&quoted).unwrap();
    let top = path[0].split('[').next().unwrap();
    let mut held = &mut values;
    for part in path.iter().copied() {
        let (key, item) = part.split_once('[').unwrap_or((part, ""));
        held = &mut held[key];
        if let Ok(item) = item.trim_end_matches(']').parse::<usize>() {
            held = &mut held[item];
        }
    }
    *held = Value::String("probe-41".to_owned());
    vec!["--set-json".to_owned(), format!("{top}={}", values[top])]
}

fn wrong_links(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let mut notes = title.split(" | ");
    let name = notes.next().unwrap();
    let notes: Vec<&str> = notes.collect();
    let excused =
        |why: &str, variable: &str| notes.contains(&format!("{why}: {variable}").as_str());
    let language = name.split(':').next().unwrap();
    let file = main_file(language);
    let files = files_of(source, file);
    let (dir, oracle) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for at in [dir.path(), oracle.path()] {
        lay_out(at, &files, false);
        chart_at(&at.join("chart"));
    }
    if language == "go" {
        let module = "module example.com/m\n\ngo 1.21\n";
        std::fs::write(dir.path().join("go.mod"), module).unwrap();
    }
    let chart = oracle.path().join("chart");
    let given = declared(&chart, &[]);
    let root = dir.path().canonicalize().unwrap();
    let printed = |env: &[(String, String)]| {
        run_with(&root, language, file, env).unwrap_or_else(|problem| panic!("{name}: {problem}"))
    };
    let usual = printed(&given);
    let chains = match ask(&root, &["stitch"]) {
        Ok(chains) => chains,
        Err(problem) => return vec![format!("{name}: stitch: {problem}")],
    };
    let chains = chains.as_array().unwrap();
    let mut failures = Vec::new();
    for (at, (variable, value)) in given.iter().enumerate() {
        let mut other = given.clone();
        other[at].1 = format!("{value}-moved");
        let matters = printed(&other) != usual;
        let found: Vec<&Value> = chains
            .iter()
            .filter(|chain| chain["env_var"] == *variable)
            .collect();
        if found.is_empty() {
            failures.push(format!(
                "{name}: the chart sets {variable}, and fr has no chain for it\n{chains:#?}"
            ));
            continue;
        }
        let here = |read: &&Value| read["file"].as_str().is_some_and(|at| at.ends_with(file));
        let reads = |chain: &&Value| {
            chain["reads"]
                .as_array()
                .unwrap()
                .iter()
                .any(|read| here(&read))
        };
        let linked = found.iter().any(reads);
        let expected = match (matters, linked) {
            (true, false) => excused("dynamic", variable),
            (false, true) => excused("by text", variable),
            _ => !excused("dynamic", variable) && !excused("by text", variable),
        };
        if !expected {
            failures.push(format!(
                "{name}: changing {variable} {} what the program prints, and fr {} a read\n{found:#?}",
                if matters { "changes" } else { "keeps" },
                if linked { "lists" } else { "lists no" },
            ));
        }
        let mut supplied = Vec::new();
        for chain in &found {
            let path: Vec<&str> = chain["values_path"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if path.is_empty() {
                continue;
            }
            let probe = probing(&chart, &path);
            let probe: Vec<&str> = probe.iter().map(String::as_str).collect();
            let moved = declared(&chart, &probe);
            let moves = moved[at].1.contains("probe-41");
            supplied.push(moves);
            if !moves && chain["conditional_on"].is_null() {
                failures.push(format!(
                    "{name}: fr says {} supplies {variable}, and setting it gives {}",
                    path.join("."),
                    moved[at].1
                ));
            }
        }
        if supplied.len() == found.len() && !supplied.contains(&true) {
            failures.push(format!(
                "{name}: no path fr names for {variable} changes its value\n{found:#?}"
            ));
        }
    }
    for chain in chains {
        let at = chain["declared_in"].as_str().unwrap();
        if !at.contains("templates") {
            failures.push(format!(
                "{name}: fr has a chain from {at}, a file the chart does not render"
            ));
        }
        let set = given
            .iter()
            .any(|(variable, _)| chain["env_var"] == *variable);
        if !set && chain["conditional_on"].is_null() {
            failures.push(format!(
                "{name}: fr has a chain the rendered chart does not set\n{chain:#}"
            ));
        }
    }
    failures
}

#[test]
fn a_program_is_linked_to_the_settings_it_reads() {
    if !ready() {
        return;
    }
    let cases = cases(include_str!("fixtures/analysis/links.txt"));
    report(
        cases.iter().copied().flat_map(wrong_links).collect(),
        cases.len(),
    );
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Offered {
    parameters: BTreeSet<(String, String, bool, String)>,
    body: Option<Sent>,
}

type Field = (String, bool, String);
type Sent = (bool, String, BTreeSet<Field>);

type Operations = BTreeMap<(String, String), Offered>;

fn named_schema<'a>(document: &'a Value, schema: &'a Value) -> (&'a Value, Option<&'a str>) {
    let name = schema["$ref"]
        .as_str()
        .and_then(|path| path.rsplit('/').next());
    match name {
        Some(name) => (&document["components"]["schemas"][name], Some(name)),
        None => (schema, None),
    }
}

fn kind_of(document: &Value, schema: &Value) -> String {
    let (_, name) = named_schema(document, schema);
    let choices = schema["anyOf"].as_array().into_iter().flatten();
    let mut chosen = choices.filter(|choice| choice["type"] != "null");
    match (name, schema["type"].as_str(), chosen.next()) {
        (Some(name), _, _) => name.to_owned(),
        (None, Some(stated), _) => stated.to_owned(),
        (None, None, Some(choice)) => kind_of(document, choice),
        (None, None, None) => String::new(),
    }
}

fn operations(document: &Value) -> Operations {
    let mut found = Operations::new();
    let paths = document["paths"].as_object().into_iter().flatten();
    for (path, item) in paths {
        let offered = item.as_object().into_iter().flatten();
        for (method, operation) in offered.filter(|(method, _)| METHODS.contains(&method.as_str()))
        {
            let listed = operation["parameters"].as_array().into_iter().flatten();
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            let parameters = listed
                .map(|one| {
                    (
                        text(&one["name"]),
                        text(&one["in"]),
                        one["required"] == true,
                        kind_of(document, &one["schema"]),
                    )
                })
                .collect();
            let sent = &operation["requestBody"];
            let body = sent["content"].as_object().and_then(|content| {
                let (form, carried) = content.iter().next()?;
                let (schema, name) = named_schema(document, &carried["schema"]);
                let needed: Vec<&str> = schema["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let fields = schema["properties"].as_object().into_iter().flatten();
                let fields = fields.map(|(field, inner)| {
                    let needs = needed.contains(&field.as_str());
                    (field.clone(), needs, kind_of(document, inner))
                });
                let whole = match name.is_some() || schema["type"] == "object" {
                    true => format!("{form} object"),
                    false => format!("{form} {}", kind_of(document, schema)),
                };
                Some((sent["required"] == true, whole, fields.collect()))
            });
            let offered = Offered { parameters, body };
            found.insert((path.clone(), method.clone()), offered);
        }
    }
    found
}

fn where_stated(real: &Offered, found: &Offered) -> Offered {
    let silent = |name: &str, place: &str| {
        let mut all = found.parameters.iter();
        all.any(|one| one.0 == name && one.1 == place && one.3.is_empty())
    };
    let parameters = real.parameters.iter().cloned().map(|mut one| {
        if silent(&one.0, &one.1) {
            one.3.clear();
        }
        one
    });
    let quiet = |field: &str| {
        let fields = found.body.iter().flat_map(|body| body.2.iter());
        fields
            .filter(|one| one.0 == field)
            .any(|one| one.2.is_empty())
    };
    let body = real.body.clone().map(|(required, whole, fields)| {
        let fields = fields.into_iter().map(|mut one| {
            if quiet(&one.0) {
                one.2.clear();
            }
            one
        });
        (required, whole, fields.collect())
    });
    Offered {
        parameters: parameters.collect(),
        body,
    }
}

fn serves(operations: &Operations, method: &str, url: &str) -> bool {
    let asked: Vec<&str> = url.trim_matches('/').split('/').collect();
    let fits = |path: &str| {
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let rest = parts.last().is_some_and(|last| last.ends_with(":path}"));
        let same = |(part, given): (&&str, &&str)| part.starts_with('{') || part == given;
        match rest {
            true => asked.len() >= parts.len() && parts.iter().zip(&asked).all(same),
            false => asked.len() == parts.len() && parts.iter().zip(&asked).all(same),
        }
    };
    let mut offered = operations.keys();
    offered.any(|(path, offer)| offer == method && fits(path))
}

fn answered(web: &Path, asks: &[String]) -> Vec<u64> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(NEXT);
    std::os::unix::fs::symlink(fixture.join("node_modules"), web.join("node_modules")).unwrap();
    let package = std::fs::read_to_string(fixture.join("package.json")).unwrap();
    std::fs::write(web.join("package.json"), package).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    drop(listener);
    let mut server = Command::new(fixture.join("node_modules/.bin/next"));
    server.args([
        "dev",
        "--webpack",
        "--hostname",
        "127.0.0.1",
        "--port",
        &port,
    ]);
    server.env("NEXT_TELEMETRY_DISABLED", "1").current_dir(web);
    let log = web.parent().unwrap().join("next.log");
    let written = std::fs::File::create(&log).unwrap();
    server.stdout(Stdio::from(written.try_clone().unwrap()));
    server.stderr(Stdio::from(written));
    let mut server = server.process_group(0).spawn().unwrap();
    let script = "const [base, ...asks] = process.argv.slice(2)\n\
        const seen = []\n\
        const end = Date.now() + 120000\n\
        for (const ask of asks) {\n\
          const [method, path] = ask.split(' ')\n\
          let status\n\
          while (status === undefined && Date.now() < end && !seen.includes(0)) {\n\
            const signal = AbortSignal.timeout(Math.max(1, end - Date.now()))\n\
            try { status = (await fetch(base + path, { method, signal })).status }\n\
            catch { await new Promise((done) => setTimeout(done, 250)) }\n\
          }\n\
          seen.push(status ?? 0)\n\
        }\n\
        console.log(JSON.stringify(seen))\n";
    let probe = web.parent().unwrap().join("probe.mjs");
    std::fs::write(&probe, script).unwrap();
    let mut asking = Command::new("node");
    asking.arg(&probe).arg(format!("http://127.0.0.1:{port}"));
    let done = asking.args(asks).output().unwrap();
    let group = format!("-{}", server.id());
    let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
    let _ = server.kill();
    let _ = server.wait();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let statuses: Vec<u64> = serde_json::from_slice(&done.stdout).unwrap();
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!statuses.contains(&0), "Next.js did not answer\n{said}");
    statuses
}

fn wrong_routes(entry: &str) -> Vec<String> {
    let (title, source) = entry.split_once('\n').unwrap();
    let mut notes = title.split(" | ");
    let name = notes.next().unwrap();
    let notes: Vec<&str> = notes.collect();
    let language = name.split(':').next().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("web");
    std::fs::create_dir_all(&root).unwrap();
    lay_out(&root, &files_of(source, "api.py"), false);
    let document = match ask(&root, &["openapi"]) {
        Ok(document) => document,
        Err(problem) => return vec![format!("{name}: openapi: {problem}")],
    };
    let found = operations(&document);
    let differences: Vec<String> = match language {
        "py" => {
            let script = "import json, api; print(json.dumps(api.app.openapi()))";
            let mut python = Command::new("python3");
            python.args(["-c", script]).current_dir(&root);
            python.env("PYTHONDONTWRITEBYTECODE", "1");
            let text = attempt(&mut python).unwrap_or_else(|problem| panic!("{name}: {problem}"));
            let real = operations(&serde_json::from_str(&text).unwrap());
            let all: BTreeSet<_> = real.keys().chain(found.keys()).collect();
            let same = |key: &(String, String)| match (real.get(key), found.get(key)) {
                (Some(real), Some(found)) => where_stated(real, found) == *found,
                _ => false,
            };
            all.into_iter()
                .filter(|key| !same(key))
                .map(|key| {
                    format!(
                        "{key:?}: FastAPI {:?}, fr {:?}",
                        real.get(key),
                        found.get(key)
                    )
                })
                .collect()
        }
        _ => {
            let probes = notes.iter().find_map(|note| note.strip_prefix("probe: "));
            let urls: Vec<&str> = probes.unwrap().split_whitespace().collect();
            let pairs = || {
                urls.iter()
                    .flat_map(|url| METHODS.map(|method| (method, *url)))
            };
            let asks: Vec<String> = pairs()
                .map(|(method, url)| format!("{} {url}", method.to_uppercase()))
                .collect();
            let statuses = answered(&root, &asks);
            pairs()
                .zip(statuses)
                .filter(|((method, url), status)| {
                    ![404, 405].contains(status) != serves(&found, method, url)
                })
                .map(|((method, url), status)| format!("{method} {url}: Next.js answers {status}"))
                .collect()
        }
    };
    match (notes.contains(&"limit"), differences.is_empty()) {
        (false, true) | (true, false) => Vec::new(),
        (true, true) => vec![format!("{name}: marked as a limit, and nothing differs")],
        (false, false) => vec![format!(
            "{name}:\n{}\n{:#}",
            differences.join("\n"),
            document["paths"]
        )],
    }
}

#[test]
fn the_contract_lists_the_routes_the_framework_serves() {
    if !ready() {
        return;
    }
    let cases = cases(include_str!("fixtures/analysis/routes.txt"));
    report(
        cases.iter().copied().flat_map(wrong_routes).collect(),
        cases.len(),
    );
}
