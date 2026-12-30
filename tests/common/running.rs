use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

pub fn attempt(command: &mut Command) -> Result<String, String> {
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
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

pub fn run_with(
    dir: &Path,
    language: &str,
    file: &str,
    env: &[(String, String)],
) -> Result<String, String> {
    let program = dir.join("built-program");
    let build = |compiler: &str, args: &[&str], target: &str| {
        attempt(
            Command::new(compiler)
                .args(args)
                .arg("-o")
                .arg(&program)
                .arg(target)
                .current_dir(dir),
        )?;
        let printed = attempt(
            Command::new(&program)
                .envs(env.iter().cloned())
                .current_dir(dir),
        );
        std::fs::remove_file(&program).unwrap();
        printed
    };
    match language {
        "py" => attempt(
            Command::new("python3")
                .arg(file)
                .env("PYTHONDONTWRITEBYTECODE", "1")
                .envs(env.iter().cloned())
                .current_dir(dir),
        ),
        "ts" => attempt(
            Command::new("node")
                .arg(file)
                .envs(env.iter().cloned())
                .current_dir(dir),
        ),
        "java" => {
            let sources = || {
                std::fs::read_dir(dir)
                    .unwrap()
                    .flatten()
                    .map(|entry| entry.path())
            };
            let written = |path: &std::path::PathBuf| path.extension() == Some("java".as_ref());
            let sources: Vec<_> = sources().filter(written).collect();
            if sources.len() == 1 {
                return attempt(
                    Command::new("java")
                        .arg(file)
                        .envs(env.iter().cloned())
                        .current_dir(dir),
                );
            }
            let classes = dir.join("built-classes");
            attempt(
                Command::new("javac")
                    .arg("-d")
                    .arg(&classes)
                    .args(&sources)
                    .current_dir(dir),
            )?;
            let printed = attempt(
                Command::new("java")
                    .arg("-cp")
                    .arg(&classes)
                    .arg(file.trim_end_matches(".java"))
                    .envs(env.iter().cloned())
                    .current_dir(dir),
            );
            std::fs::remove_dir_all(&classes).unwrap();
            printed
        }
        "go" => build("go", &["build"], "."),
        "rs" => build("rustc", &["--edition", "2021", "-A", "warnings"], file),
        other => panic!("no runtime for {other}"),
    }
}

pub fn run(dir: &Path, language: &str, file: &str) -> Result<String, String> {
    run_with(dir, language, file, &[])
}

pub fn answer(dir: &Path, command: &[&str]) -> Value {
    ask(dir, command).unwrap_or_else(|problem| panic!("fr {command:?}: {problem}"))
}

pub fn ask(dir: &Path, command: &[&str]) -> Result<Value, String> {
    let done = Command::new(env!("CARGO_BIN_EXE_fr"))
        .args(["--no-cache", "--json", "-C"])
        .arg(dir)
        .args(command)
        .output()
        .unwrap();
    if !done.status.success() {
        let said = [&done.stderr, &done.stdout].map(|text| String::from_utf8_lossy(text));
        return Err(said.join("\n"));
    }
    Ok(serde_json::from_slice(&done.stdout).unwrap())
}

pub fn report(failures: Vec<String>, total: usize) {
    assert!(
        failures.is_empty(),
        "{} of {total} cases failed\n\n{}",
        failures.len(),
        failures.join("\n----\n")
    );
}

pub fn word_at(line: &str, at: usize, word: &str) -> bool {
    let inside = |c: char| c.is_alphanumeric() || c == '_';
    line.get(at..).is_some_and(|rest| rest.starts_with(word))
        && !line[..at].chars().next_back().is_some_and(inside)
        && !line[at + word.len()..].chars().next().is_some_and(inside)
}

pub struct Marked {
    pub label: String,
    pub name: String,
    pub line: usize,
    pub col: usize,
}

pub fn marks(text: &str) -> Vec<Marked> {
    let mut found = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let Some(at) = line.rfind("//").or_else(|| line.rfind('#')) else {
            continue;
        };
        let note = line[at..].trim_start_matches(['/', '#']);
        let Some((label, name)) = note.split_once(' ') else {
            continue;
        };
        if let Some(col) = (0..at).find(|col| word_at(line, *col, name)) {
            found.push(Marked {
                label: label.to_owned(),
                name: name.to_owned(),
                line: n + 1,
                col: col + 1,
            });
        }
    }
    found
}
