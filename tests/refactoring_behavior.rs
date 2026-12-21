mod common;

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Keep,
    Refuse,
    Warn,
}
use Expect::{Keep, Refuse, Warn};

struct Case {
    name: &'static str,
    file: &'static str,
    source: &'static str,
    command: &'static [&'static str],
    expect: Expect,
}

const INLINE: &[&str] = &["inline", "@"];
const CALL: &[&str] = &["inline", "@", "--call"];
const EXTRACT: &[&str] = &["extract", "@@", "picked"];
const EXTRACT_ALL: &[&str] = &["extract", "@@", "picked", "--all"];
const FUNCTION: &[&str] = &["extract", "@@", "picked", "--function"];
const DELETE: &[&str] = &["delete", "@"];

fn case(
    name: &'static str,
    file: &'static str,
    command: &'static [&'static str],
    expect: Expect,
    source: &'static str,
) -> Case {
    Case {
        name,
        file,
        source,
        command,
        expect,
    }
}

fn cases(command: &'static [&'static str], text: &'static str) -> Vec<Case> {
    text.split("##### ")
        .skip(1)
        .map(|entry| {
            let (title, source) = entry.split_once('\n').unwrap();
            let mut title = title.split(" | ");
            let (expect, name) = (title.next().unwrap(), title.next().unwrap());
            let rest = title.next().into_iter().flat_map(|rest| rest.split(" => "));
            let command: Vec<&'static str> = command.iter().copied().chain(rest).collect();
            let file = match name.split(':').next().unwrap() {
                "py" => "a.py",
                "ts" => "a.ts",
                "go" => "a.go",
                "rs" => "a.rs",
                "sh" => "a.sh",
                "java" => "Main.java",
                "crate" => "src/main.rs",
                "module" => "main.go",
                other => panic!("no language named {other}"),
            };
            let expect = match expect {
                "keep" => Keep,
                "refuse" => Refuse,
                "warn" => Warn,
                other => panic!("no expectation named {other}"),
            };
            case(name, file, command.leak(), expect, source)
        })
        .collect()
}

fn finish(command: &mut Command) -> Option<Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Some(child.wait_with_output().unwrap())
}

fn run(dir: &Path, file: &str) -> String {
    let built = tempfile::tempdir().unwrap();
    let program = built.path().join("program");
    let compile = |compiler: &str, args: &[&str], file: &str| {
        let compiled = Command::new(compiler)
            .args(args)
            .arg("-o")
            .arg(&program)
            .arg(file)
            .current_dir(dir)
            .output()
            .unwrap();
        (!compiled.status.success()).then(|| {
            format!(
                "does not compile:\n{}",
                String::from_utf8_lossy(&compiled.stderr)
            )
        })
    };
    let (mut command, broken) = match file.rsplit('.').next().unwrap() {
        "py" => (Command::new("python3"), None),
        "ts" => (Command::new("node"), None),
        "java" => (Command::new("java"), None),
        "sh" => (Command::new("bash"), None),
        "go" if dir.join("go.mod").exists() => {
            (Command::new(&program), compile("go", &["build"], "."))
        }
        "go" => (Command::new(&program), compile("go", &["build"], file)),
        "rs" => (
            Command::new(&program),
            compile("rustc", &["--edition", "2021", "-A", "warnings"], file),
        ),
        other => panic!("no runtime for {other}"),
    };
    if let Some(error) = broken {
        return error;
    }
    if [".py", ".ts", ".java", ".sh"]
        .iter()
        .any(|end| file.ends_with(end))
    {
        command.arg(file);
    }
    command.env("PYTHONDONTWRITEBYTECODE", "1");
    let Some(output) = finish(command.current_dir(dir)) else {
        return "still running after 20 seconds".to_owned();
    };
    let status = output.status.success();
    let errors = String::from_utf8_lossy(&output.stderr);
    format!(
        "{}exit {status}\n{}",
        String::from_utf8_lossy(&output.stdout),
        if status { "" } else { &errors }
    )
}

fn position(source: &str, at: usize) -> String {
    let before = &source[..at];
    let line = before.matches('\n').count() + 1;
    let column = at - before.rfind('\n').map_or(0, |n| n + 1) + 1;
    format!("{line}:{column}")
}

fn written(root: &Path) -> String {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path.strip_prefix(root).unwrap().display();
            format!("\n=== {name}\n{}", std::fs::read_to_string(path).unwrap())
        })
        .collect()
}

fn failure(case: &Case) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let mut marked = (case.file, "1:1".to_owned(), "1:1".to_owned());
    let mut old_name = String::new();
    for (n, part) in case.source.split("\n=== ").enumerate() {
        let (name, text) = match n {
            0 => (case.file, part),
            _ => part.split_once('\n').unwrap(),
        };
        let plain = text.replacen("<|", "", 1);
        if let Some(start) = text.find("<|") {
            let end = plain.find("|>").unwrap_or(0);
            let plain = plain.replacen("|>", "", 1);
            marked = (name, position(&plain, start), position(&plain, end));
            old_name = plain[start..end.max(start)].to_owned();
        }
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, plain.replacen("|>", "", 1)).unwrap();
    }
    let source = written(dir.path());
    let before = run(dir.path(), case.file);
    assert!(
        before.contains("exit true"),
        "{}: the original does not run:\n{before}",
        case.name
    );

    let (file, start, end) = marked;
    let at = format!("{file}:{start}");
    let range = format!("{at}-{end}");
    let fr = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fr"))
            .args(["--no-cache", "-C"])
            .arg(dir.path())
            .args(case.command.iter().map(|arg| match *arg {
                "@" => at.as_str(),
                "@@" => range.as_str(),
                "@file" => case.file,
                "@lang" => match case.file.rsplit('.').next().unwrap() {
                    "py" => "python",
                    "ts" => "typescript",
                    "rs" => "rust",
                    "sh" => "bash",
                    other => other,
                },
                other => other,
            }))
            .args(flags)
            .output()
            .unwrap()
    };
    let warned: Vec<(String, usize)> = match case.expect {
        Warn => serde_json::from_slice::<serde_json::Value>(&fr(&["--json"]).stdout)
            .ok()
            .and_then(|report| report["warnings"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|warning| {
                let file = warning["file"].as_str()?.to_owned();
                Some((file, warning["line"].as_u64()? as usize))
            })
            .collect(),
        _ => Vec::new(),
    };
    let answer = fr(&["--write"]);
    let said = String::from_utf8_lossy(&answer.stderr).into_owned();
    let after_source = written(dir.path());

    if !answer.status.success() {
        if answer.status.code().is_none_or(|code| code == 101) {
            return Some(format!("{}: fr crashed: {said}", case.name));
        }
        if after_source != source {
            return Some(format!("{}: refused but wrote:\n{after_source}", case.name));
        }
        return (case.expect == Keep)
            .then(|| format!("{}: refused a safe edit: {said}", case.name));
    }
    if after_source == source {
        let may_do_nothing = matches!(case.command[0], "imports" | "restructure");
        let nothing_to_do = may_do_nothing && case.expect == Refuse;
        return (!nothing_to_do)
            .then(|| format!("{}: reported success and changed nothing", case.name));
    }
    let after = run(dir.path(), case.file);
    if after != before && case.expect == Warn {
        let named = warned.iter().any(|(file, line)| {
            std::fs::read_to_string(dir.path().join(file))
                .ok()
                .and_then(|text| text.lines().nth(line.wrapping_sub(1)).map(str::to_owned))
                .is_some_and(|text| text.contains(&old_name))
        });
        return (!named).then(|| {
            format!(
                "{}: left a use of `{old_name}` behind and named no such line: {warned:?}\n{after_source}",
                case.name
            )
        });
    }
    if after != before {
        return Some(format!(
            "{}: CHANGED BEHAVIOR\n{after_source}\nbefore:\n{before}\nafter:\n{after}",
            case.name
        ));
    }
    (case.expect != Keep).then(|| {
        format!(
            "{}: the witness did not tell the edit apart:\n{after_source}",
            case.name
        )
    })
}

fn check(cases: &[Case]) {
    let missing: Vec<String> = [
        ("python3", "--version"),
        ("node", "--version"),
        ("go", "version"),
        ("java", "--version"),
        ("rustc", "--version"),
        ("bash", "--version"),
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
    common::require_on_ci("refactoring behavior", &missing);
    if !missing.is_empty() {
        eprintln!("refactoring behavior skipped: {missing:?} absent");
        return;
    }
    let failures: Vec<String> = cases.iter().filter_map(failure).collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases failed\n\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n----\n")
    );
}

#[test]
fn inlining_a_variable_preserves_behavior() {
    check(&[
        case("py: plain use", "a.py", INLINE, Keep,
            "def f(a, b):\n    <|n|> = a + b\n    return n * 2\n\nprint(f(2, 3))\n"),
        case("py: adjacent call", "a.py", INLINE, Keep,
            "def read():\n    print('read')\n    return 4\n\ndef f():\n    <|n|> = read()\n    return n + 1\n\nprint(f())\n"),
        case("py: input reassigned", "a.py", INLINE, Refuse,
            "def f(a):\n    <|old|> = a\n    a = 2\n    return old + a\n\nprint(f(1))\n"),
        case("py: input augmented", "a.py", INLINE, Refuse,
            "def f(a):\n    <|old|> = a * 10\n    a += 2\n    return old\n\nprint(f(1))\n"),
        case("py: call moved past a call", "a.py", INLINE, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    <|first|> = say(1)\n    say(2)\n    return first\n\nprint(f())\n"),
        case("py: call moved into a loop", "a.py", INLINE, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    total = 0\n    <|step|> = say(1)\n    for _ in range(3):\n        total += step\n    return total\n\nprint(f())\n"),
        case("py: call moved into a branch", "a.py", INLINE, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f(wanted):\n    <|got|> = say(1)\n    if wanted:\n        return got\n    return 0\n\nprint(f(False))\n"),
        case("py: call moved into a closure", "a.py", INLINE, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    <|got|> = say(1)\n    return lambda: got\n\ng = f()\nprint('made')\nprint(g())\n"),
        case("py: shared list", "a.py", INLINE, Refuse,
            "def f():\n    <|items|> = [1]\n    items.append(2)\n    return items\n\nprint(f())\n"),
        case("ts: plain use", "a.ts", INLINE, Keep,
            "function f(a: number, b: number) {\n    const <|n|> = a + b;\n    return n * 2;\n}\nconsole.log(f(2, 3));\n"),
        case("ts: input reassigned", "a.ts", INLINE, Refuse,
            "function f(a: number) {\n    const <|old|> = a;\n    a = 2;\n    return old + a;\n}\nconsole.log(f(1));\n"),
        case("ts: input incremented", "a.ts", INLINE, Refuse,
            "function f(a: number) {\n    const <|old|> = a * 10;\n    a++;\n    return old;\n}\nconsole.log(f(1));\n"),
        case("ts: call moved into a loop", "a.ts", INLINE, Refuse,
            "function say(n: number) { console.log(n); return n; }\nfunction f() {\n    let total = 0;\n    const <|step|> = say(1);\n    for (let i = 0; i < 3; i++) {\n        total += step;\n    }\n    return total;\n}\nconsole.log(f());\n"),
        case("ts: shared array", "a.ts", INLINE, Refuse,
            "function f() {\n    const <|items|> = [1];\n    items.push(2);\n    return items.length;\n}\nconsole.log(f());\n"),
        case("go: plain use", "a.go", INLINE, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc f(a int, b int) int {\n\t<|n|> := a + b\n\treturn n * 2\n}\n\nfunc main() {\n\tfmt.Println(f(2, 3))\n}\n"),
        case("go: input incremented", "a.go", INLINE, Refuse,
            "package main\n\nimport \"fmt\"\n\nfunc f(a int) int {\n\t<|old|> := a * 10\n\ta++\n\treturn old + a\n}\n\nfunc main() {\n\tfmt.Println(f(1))\n}\n"),
        case("rs: plain use", "a.rs", INLINE, Keep,
            "fn f(a: i32, b: i32) -> i32 {\n    let <|n|> = a + b;\n    n * 2\n}\nfn main() { println!(\"{}\", f(2, 3)); }\n"),
        case("rs: input reassigned", "a.rs", INLINE, Refuse,
            "fn f(mut a: i32) -> i32 {\n    let <|old|> = a * 10;\n    a += 2;\n    old + a\n}\nfn main() { println!(\"{}\", f(1)); }\n"),
        case("rs: call moved past a call", "a.rs", INLINE, Refuse,
            "fn say(n: i32) -> i32 { println!(\"{n}\"); n }\nfn f() -> i32 {\n    let <|first|> = say(1);\n    say(2);\n    first\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("py: list operand mutated", "a.py", INLINE, Refuse, "def f():\n    a = [1]\n    <|c|> = a + [2]\n    a.append(9)\n    return c\n\nprint(f())\n"),
        case("py: length before growth", "a.py", INLINE, Refuse, "def f(xs):\n    <|n|> = len(xs)\n    xs.append(1)\n    return n\n\nprint(f([]))\n"),
        case("py: names swapped", "a.py", INLINE, Refuse, "def f(a, b):\n    <|old|> = a\n    a, b = b, a\n    return old, a, b\n\nprint(f(1, 2))\n"),
        case("py: loop target reuses the name", "a.py", INLINE, Refuse, "def f(i):\n    <|old|> = i\n    for i in range(3):\n        pass\n    return old\n\nprint(f(9))\n"),
        case("py: early return skips the call", "a.py", INLINE, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f(stop):\n    <|got|> = say(1)\n    if stop:\n        return 0\n    return got\n\nprint(f(True))\n"),
        case("py: global changed by a call", "a.py", INLINE, Refuse, "count = 1\n\ndef bump():\n    global count\n    count += 1\n\ndef f():\n    <|old|> = count\n    bump()\n    return old\n\nprint(f())\n"),
        case("py: attribute changed by a call", "a.py", INLINE, Refuse, "class Box:\n    v = 1\n\ndef bump(box):\n    box.v += 1\n\ndef f(box):\n    <|old|> = box.v\n    bump(box)\n    return old\n\nprint(f(Box()))\n"),
        case("py: conditional binding", "a.py", INLINE, Refuse, "def f(wide):\n    size = 1\n    if wide:\n        <|size|> = 2\n    return size\n\nprint(f(False))\n"),
        case("py: comprehension use of a call", "a.py", INLINE, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f():\n    <|got|> = say(1)\n    return [got for _ in range(3)]\n\nprint(f())\n"),
        case("py: unrelated call between", "a.py", INLINE, Keep, "def f(a, b):\n    <|n|> = a + b\n    print(\"working\")\n    return n\n\nprint(f(1, 2))\n"),
        case("py: formatted string", "a.py", INLINE, Keep, "def f(a, b):\n    <|n|> = a + b\n    return f\"total {n}\"\n\nprint(f(1, 2))\n"),
        case("py: constant used in a function", "a.py", INLINE, Keep, "<|LIMIT|> = 10\n\ndef f(n):\n    return n > LIMIT\n\nprint(f(11))\n"),
        case("py: same name in another function", "a.py", INLINE, Keep, "def g():\n    n = 1\n    n += 1\n    return n\n\ndef f(a):\n    <|n|> = a * 2\n    return n + 1\n\nprint(f(1), g())\n"),
        case("ts: captured counter", "a.ts", INLINE, Refuse, "let count = 0;\nfunction bump() { count++; }\nfunction f() {\n    const <|old|> = count;\n    bump();\n    return old;\n}\nconsole.log(f());\n"),
        case("ts: destructuring swap", "a.ts", INLINE, Refuse, "function f(a: number, b: number) {\n    const <|old|> = a;\n    [a, b] = [b, a];\n    return old * 10 + a;\n}\nconsole.log(f(1, 2));\n"),
        case("ts: logged call", "a.ts", INLINE, Keep, "function say(n: number) { console.log(n); return n; }\nfunction f() {\n    const <|got|> = say(1);\n    console.log(got);\n}\nf();\n"),
        case("go: write through an earlier pointer", "a.go", INLINE, Refuse, "package main\n\nimport \"fmt\"\n\nfunc f(a int) int {\n\tp := &a\n\t<|old|> := a\n\t*p = 5\n\treturn old\n}\n\nfunc main() {\n\tfmt.Println(f(1))\n}\n"),
        case("go: formatted message", "a.go", INLINE, Keep, "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tn := 2\n\t<|msg|> := fmt.Sprintf(\"n=%d\", n)\n\tfmt.Println(msg)\n}\n"),
        case("rs: shadowed input", "a.rs", INLINE, Refuse, "fn f(a: i32) -> i32 {\n    let <|old|> = a;\n    let a = 2;\n    old * 10 + a\n}\nfn main() { println!(\"{}\", f(1)); }\n"),
        case("rs: input lent out", "a.rs", INLINE, Refuse, "fn bump(n: &mut i32) { *n += 1; }\nfn f(mut a: i32) -> i32 {\n    let <|old|> = a;\n    bump(&mut a);\n    old * 10 + a\n}\nfn main() { println!(\"{}\", f(1)); }\n"),
        case("rs: binding lent out", "a.rs", INLINE, Refuse, "fn bump(n: &mut i32) { *n += 1; }\nfn f() -> i32 {\n    let mut <|n|> = 1;\n    bump(&mut n);\n    n\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("java: plain use", "A.java", INLINE, Keep, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int a = 2;\n        int <|n|> = a + 3;\n        System.out.println(n * 2);\n    }\n}\n"),
        case("java: printed call", "A.java", INLINE, Keep, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int <|got|> = say(1);\n        System.out.println(got);\n    }\n}\n"),
        case("java: input incremented", "A.java", INLINE, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int a = 2;\n        int <|old|> = a;\n        a++;\n        System.out.println(old * 10 + a);\n    }\n}\n"),
        case("java: call moved past a call", "A.java", INLINE, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int <|got|> = say(1);\n        say(2);\n        System.out.println(got);\n    }\n}\n"),
        case("java: call moved into a loop", "A.java", INLINE, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int total = 0;\n        int <|got|> = say(1);\n        for (int i = 0; i < 3; i++) {\n            total += got;\n        }\n        System.out.println(total);\n    }\n}\n"),
        case("rs: shared slice read in a loop condition", "a.rs", INLINE, Keep, "fn pass(n: usize) -> usize { n }\nfn f(v: &[usize], n: usize) -> usize {\n    let <|first|> = v[0];\n    let mut end = pass(n);\n    while end > first && pass(end) > 0 {\n        end -= 1;\n    }\n    end - first\n}\nfn main() { println!(\"{}\", f(&[2], 9)); }\n"),
        case("rs: place changed through a mutable borrow", "a.rs", INLINE, Refuse, "fn bump(v: &mut [i32]) { v[0] += 1; }\nfn f(v: &mut [i32]) -> i32 {\n    let <|old|> = v[0];\n    bump(v);\n    old * 10 + v[0]\n}\nfn main() { println!(\"{}\", f(&mut [1])); }\n"),
        case("rs: failing index moved into a branch", "a.rs", INLINE, Refuse, "fn f(v: &[i32], wanted: bool) -> i32 {\n    let <|got|> = v[0];\n    if wanted {\n        return got;\n    }\n    0\n}\nfn main() {\n    std::panic::set_hook(Box::new(|_| {}));\n    let ran = std::panic::catch_unwind(|| f(&[], false));\n    println!(\"{}\", ran.is_ok());\n}\n"),
        case("py: missing key moved past other work", "a.py", INLINE, Refuse, "def f(d):\n    try:\n        <|got|> = d[\"k\"]\n        print(\"found\")\n        return got\n    except KeyError:\n        return 0\n\nprint(f({}))\n"),
    ]);
}

#[test]
fn inlining_a_call_preserves_behavior() {
    check(&[
        case("py: plain arguments", "a.py", CALL, Keep,
            "def area(w, h):\n    return w * h\n\ndef f(a):\n    return <|area|>(a + 1, 3) + 1\n\nprint(f(2))\n"),
        case("py: one effect", "a.py", CALL, Keep,
            "def say(n):\n    print(n)\n    return n\n\ndef twice(n):\n    return n * 2\n\nprint(<|twice|>(say(4)))\n"),
        case("py: arguments run out of order", "a.py", CALL, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef minus(a, b):\n    return b - a\n\nprint(<|minus|>(say(1), say(2)))\n"),
        case("py: argument behind a short circuit", "a.py", CALL, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef both(ready, n):\n    return ready and n\n\nprint(<|both|>(False, say(2)))\n"),
        case("py: argument behind a conditional", "a.py", CALL, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef pick(ready, n):\n    return n if ready else 0\n\nprint(<|pick|>(False, say(2)))\n"),
        case("py: body effect before the argument", "a.py", CALL, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef add(n):\n    return say(1) + n\n\nprint(<|add|>(say(2)))\n"),
        case("ts: arguments run out of order", "a.ts", CALL, Refuse,
            "function say(n: number) { console.log(n); return n; }\nfunction minus(a: number, b: number) { return b - a; }\nconsole.log(<|minus|>(say(1), say(2)));\n"),
        case("ts: argument behind a short circuit", "a.ts", CALL, Refuse,
            "function say(n: number) { console.log(n); return n; }\nfunction both(ready: boolean, n: number) { return ready && n; }\nconsole.log(<|both|>(false, say(2)));\n"),
        case("go: plain arguments", "a.go", CALL, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc area(w int, h int) int {\n\treturn w * h\n}\n\nfunc main() {\n\ta := 2\n\tfmt.Println(<|area|>(a+1, 3) + 1)\n}\n"),
        case("rs: plain arguments", "a.rs", CALL, Keep,
            "fn area(w: i32, h: i32) -> i32 { w * h }\nfn main() { let a = 2; println!(\"{}\", a); let b = <|area|>(a + 1, 3) + 1; println!(\"{}\", b); }\n"),
        case("rs: argument behind a short circuit", "a.rs", CALL, Refuse,
            "fn say(n: i32) -> bool { println!(\"{n}\"); n > 0 }\nfn both(ready: bool, n: bool) -> bool { ready && n }\nfn main() { let b = <|both|>(false, say(2)); println!(\"{}\", b); }\n"),
        case("py: one effect out of order with a literal", "a.py", CALL, Keep, "def say(n):\n    print(n)\n    return n\n\ndef minus(a, b):\n    return b - a\n\nprint(<|minus|>(say(1), 2))\n"),
        case("py: argument changes another argument", "a.py", CALL, Refuse, "n = 1\n\ndef bump():\n    global n\n    n += 1\n    return n\n\ndef minus(a, b):\n    return b * 10 + a\n\nprint(<|minus|>(n, bump()))\n"),
        case("py: body reads a global the argument changes", "a.py", CALL, Refuse, "n = 1\n\ndef bump():\n    global n\n    n += 1\n    return n\n\ndef add(a):\n    return n * 10 + a\n\nprint(<|add|>(bump()))\n"),
        case("go: arguments run out of order", "a.go", CALL, Refuse, "package main\n\nimport \"fmt\"\n\nfunc say(n int) int {\n\tfmt.Println(n)\n\treturn n\n}\n\nfunc minus(a int, b int) int {\n\treturn b - a\n}\n\nfunc main() {\n\tfmt.Println(<|minus|>(say(1), say(2)))\n}\n"),
        case("java: arguments run out of order", "A.java", CALL, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    static int minus(int a, int b) {\n        return b - a;\n    }\n\n    public static void main(String[] args) {\n        int c = <|minus|>(say(1), say(2));\n        System.out.println(c);\n    }\n}\n"),
        case("java: plain arguments", "A.java", CALL, Keep, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    static int area(int a, int b) {\n        return a * b;\n    }\n\n    public static void main(String[] args) {\n        int c = <|area|>(2, 3) + 1;\n        System.out.println(c);\n    }\n}\n"),
    ]);
}

#[test]
fn extracting_a_variable_preserves_behavior() {
    check(&[
        case("py: plain expression", "a.py", EXTRACT, Keep,
            "def f(a, b):\n    return (<|a + b|>) * 2\n\nprint(f(2, 3))\n"),
        case("py: first call", "a.py", EXTRACT, Keep,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    return <|say(1)|> + say(2)\n\nprint(f())\n"),
        case("py: call pulled ahead of a call", "a.py", EXTRACT, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    return say(1) + <|say(2)|>\n\nprint(f())\n"),
        case("py: call pulled out of a short circuit", "a.py", EXTRACT, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f(ready):\n    return ready and <|say(2)|>\n\nprint(f(False))\n"),
        case("py: division pulled out of a guard", "a.py", EXTRACT, Refuse,
            "def f(n):\n    return n != 0 and <|10 // n|> > 1\n\nprint(f(0))\n"),
        case("py: call pulled out of a loop condition", "a.py", EXTRACT, Refuse,
            "left = [1, 2, 3]\n\ndef take():\n    return left.pop()\n\ndef f():\n    seen = 0\n    while <|take()|> != 1:\n        seen += 1\n    return seen\n\nprint(f())\n"),
        case("py: changing input in a loop condition", "a.py", EXTRACT, Refuse,
            "def f(n):\n    seen = 0\n    while <|n * 2|> < 9 and seen < 20:\n        n += 1\n        seen += 1\n    return seen\n\nprint(f(1))\n"),
        case("py: every occurrence of a call", "a.py", EXTRACT_ALL, Refuse,
            "def say(n):\n    print(n)\n    return n\n\ndef f():\n    a = <|say(1)|>\n    b = say(1)\n    return a + b\n\nprint(f())\n"),
        case("py: occurrences across a write", "a.py", EXTRACT_ALL, Refuse,
            "def f(n):\n    a = <|n * 2|>\n    n = 5\n    b = n * 2\n    return a + b\n\nprint(f(1))\n"),
        case("ts: plain expression", "a.ts", EXTRACT, Keep,
            "function f(a: number, b: number) {\n    return (<|a + b|>) * 2;\n}\nconsole.log(f(2, 3));\n"),
        case("ts: call pulled out of a short circuit", "a.ts", EXTRACT, Refuse,
            "function say(n: number) { console.log(n); return n; }\nfunction f(ready: boolean) {\n    return ready && <|say(2)|>;\n}\nconsole.log(f(false));\n"),
        case("ts: changing input in a loop condition", "a.ts", EXTRACT, Refuse,
            "function f(n: number) {\n    let seen = 0;\n    while (<|n * 2|> < 9 && seen < 20) {\n        n++;\n        seen++;\n    }\n    return seen;\n}\nconsole.log(f(1));\n"),
        case("go: plain expression", "a.go", EXTRACT, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc f(a int, b int) int {\n\treturn (<|a + b|>) * 2\n}\n\nfunc main() {\n\tfmt.Println(f(2, 3))\n}\n"),
        case("rs: plain expression", "a.rs", EXTRACT, Keep,
            "fn f(a: i32, b: i32) -> i32 {\n    (<|a + b|>) * 2\n}\nfn main() { println!(\"{}\", f(2, 3)); }\n"),
        case("rs: call pulled out of a short circuit", "a.rs", EXTRACT, Refuse,
            "fn say(n: i32) -> bool { println!(\"{n}\"); n > 0 }\nfn f(ready: bool) -> bool {\n    ready && <|say(2)|>\n}\nfn main() { println!(\"{}\", f(false)); }\n"),
        case("py: condition", "a.py", EXTRACT, Keep, "def f(a, b):\n    if <|a + b|> > 3:\n        return 1\n    return 0\n\nprint(f(2, 3))\n"),
        case("py: every pure occurrence", "a.py", EXTRACT_ALL, Keep, "def f(n):\n    a = <|n * 2|>\n    b = n * 2\n    return a + b\n\nprint(f(3))\n"),
        case("py: later condition", "a.py", EXTRACT, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f(n):\n    if n:\n        return 1\n    elif <|say(2)|> > 1:\n        return 2\n    return 3\n\nprint(f(True))\n"),
        case("py: comprehension body", "a.py", EXTRACT, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f():\n    return [<|say(1)|> for _ in range(2)]\n\nprint(f())\n"),
        case("py: lambda body", "a.py", EXTRACT, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f():\n    return lambda: <|say(1)|>\n\ng = f()\nprint(\"made\")\nprint(g())\n"),
        case("py: chained comparison", "a.py", EXTRACT, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef f(n):\n    return 5 < n < <|say(9)|>\n\nprint(f(1))\n"),
        case("py: running total", "a.py", EXTRACT, Refuse, "total = 1\n\ndef bump():\n    global total\n    total = 10\n    return 5\n\ndef f():\n    global total\n    total += <|bump()|>\n    return total\n\nprint(f())\n"),
        case("ts: ternary", "a.ts", EXTRACT, Refuse, "function say(n: number) { console.log(n); return n; }\nfunction f(ready: boolean) {\n    return ready ? <|say(2)|> : 0;\n}\nconsole.log(f(false));\n"),
        case("ts: object fields", "a.ts", EXTRACT, Refuse, "function say(n: number) { console.log(n); return n; }\nfunction f() {\n    return { a: say(1), b: <|say(2)|> };\n}\nconsole.log(f());\n"),
        case("ts: optional call", "a.ts", EXTRACT, Refuse, "function say(n: number) { console.log(n); return n; }\nfunction f(g?: (n: number) => number) {\n    return g?.(<|say(2)|>);\n}\nconsole.log(f());\n"),
        case("go: loop condition", "a.go", EXTRACT, Refuse, "package main\n\nimport \"fmt\"\n\nfunc f() int {\n\tseen := 0\n\tfor i := 0; <|i * 2|> < 6 && seen < 20; i++ {\n\t\tseen++\n\t}\n\treturn seen\n}\n\nfunc main() {\n\tfmt.Println(f())\n}\n"),
        case("java: plain expression", "A.java", EXTRACT, Keep, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int a = 2;\n        System.out.println((<|a + 3|>) * 2);\n    }\n}\n"),
        case("java: call pulled out of a short circuit", "A.java", EXTRACT, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        boolean ready = args.length > 0;\n        boolean c = ready && <|say(2) > 1|>;\n        System.out.println(c);\n    }\n}\n"),
        case("java: call pulled out of a ternary", "A.java", EXTRACT, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    public static void main(String[] args) {\n        int c = args.length > 0 ? <|say(2)|> : 0;\n        System.out.println(c);\n    }\n}\n"),
    ]);
}

#[test]
fn extracting_a_function_preserves_behavior() {
    check(&[
        case("py: statements with an effect", "a.py", FUNCTION, Keep,
            "def f(a):\n    <|b = a + 1\n    print(b)|>\n    return b * 2\n\nprint(f(2))\n"),
        case("py: early return", "a.py", FUNCTION, Keep,
            "def f(a):\n    <|if a > 2:\n        return 9|>\n    return a\n\nprint(f(2), f(3))\n"),
        case("ts: mutated binding", "a.ts", FUNCTION, Keep,
            "function f(a: number): number {\n    let b: number = 1;\n    <|b = b + a;\n    console.log(b);|>\n    return b;\n}\nconsole.log(f(2));\n"),
        case("go: mutated binding", "a.go", FUNCTION, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc f(a int) int {\n\tvar b int = 1\n\t<|b = b + a\n\tfmt.Println(b)|>\n\treturn b\n}\n\nfunc main() {\n\tfmt.Println(f(2))\n}\n"),
        case("rs: mutated binding", "a.rs", FUNCTION, Keep,
            "fn f(a: i32) -> i32 {\n    let mut b: i32 = 1;\n    <|b = b + a;\n    println!(\"{}\", b);|>\n    b\n}\nfn main() { println!(\"{}\", f(2)); }\n"),
    ]);
}

#[test]
fn deleting_a_declaration_preserves_behavior() {
    check(&[
        case("py: unused function", "a.py", DELETE, Keep,
            "def <|unused|>():\n    return 1\n\ndef f():\n    return 2\n\nprint(f())\n"),
        case("py: used function", "a.py", DELETE, Refuse,
            "def <|used|>():\n    return 1\n\nprint(used())\n"),
        case("py: initializer with an effect", "a.py", DELETE, Refuse,
            "def say(n):\n    print(n)\n    return n\n\n<|ignored|> = say(1)\nprint('done')\n"),
        case("py: decorator with an effect", "a.py", DELETE, Refuse,
            "seen = []\n\ndef register(f):\n    seen.append(f.__name__)\n    return f\n\n@register\ndef <|hook|>():\n    return 1\n\nprint(seen)\n"),
        case("ts: initializer with an effect", "a.ts", DELETE, Refuse,
            "function say(n: number) { console.log(n); return n; }\nconst <|ignored|> = say(1);\nconsole.log('done');\n"),
        case("ts: unused function", "a.ts", DELETE, Keep,
            "function <|unused|>() { return 1; }\nconsole.log('done');\n"),
        case("go: initializer with an effect", "a.go", DELETE, Refuse,
            "package main\n\nimport \"fmt\"\n\nfunc say(n int) int {\n\tfmt.Println(n)\n\treturn n\n}\n\nvar <|ignored|> = say(1)\n\nfunc main() {\n\tfmt.Println(\"done\")\n}\n"),
        case("rs: unused function", "a.rs", DELETE, Keep,
            "fn <|unused|>() -> i32 { 1 }\nfn main() { println!(\"done\"); }\n"),
        case("rs: initializer with an effect", "a.rs", DELETE, Refuse,
            "fn say(n: i32) -> i32 { println!(\"{n}\"); n }\nfn main() {\n    let <|ignored|> = say(1);\n    println!(\"done\");\n}\n"),
        case("py: unused constant", "a.py", DELETE, Keep, "<|UNUSED|> = 3\nprint(\"done\")\n"),
        case("py: unused static method", "a.py", DELETE, Keep, "class A:\n    def keep(self):\n        return 1\n\n    @staticmethod\n    def <|unused|>():\n        return 2\n\nprint(A().keep())\n"),
        case("py: class body with an effect", "a.py", DELETE, Refuse, "class <|Unused|>:\n    print(\"defined\")\n\nprint(\"done\")\n"),
        case("py: default argument with an effect", "a.py", DELETE, Refuse, "def say(n):\n    print(n)\n    return n\n\ndef <|unused|>(n=say(1)):\n    return n\n\nprint(\"done\")\n"),
        case("py: decorated method", "a.py", DELETE, Refuse, "seen = []\n\ndef register(f):\n    seen.append(f.__name__)\n    return f\n\nclass A:\n    x = 1\n\n    @register\n    def <|hook|>(self):\n        return 1\n\nprint(seen)\n"),
        case("ts: static field with an effect", "a.ts", DELETE, Refuse, "function say(n: number) { console.log(n); return n; }\nclass <|Unused|> {\n    static first = say(1);\n}\nconsole.log(\"done\");\n"),
        case("ts: instance field with a call", "a.ts", DELETE, Keep, "function say(n: number) { console.log(n); return n; }\nclass <|Unused|> {\n    first = say(1);\n}\nconsole.log(\"done\");\n"),
        case("go: unused function", "a.go", DELETE, Keep, "package main\n\nimport \"fmt\"\n\nfunc <|unused|>() int {\n\treturn 1\n}\n\nfunc main() {\n\tfmt.Println(\"done\")\n}\n"),
        case("java: initializer with an effect", "A.java", DELETE, Refuse, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    static int <|ignored|> = say(1);\n\n    public static void main(String[] args) {\n        System.out.println(\"done\");\n    }\n}\n"),
        case("java: unused method", "A.java", DELETE, Keep, "public class A {\n    static int say(int n) {\n        System.out.println(n);\n        return n;\n    }\n\n    static int <|unused|>() {\n        return 1;\n    }\n\n    public static void main(String[] args) {\n        System.out.println(\"done\");\n    }\n}\n"),
    ]);
}

#[test]
fn inverting_an_if_preserves_behavior() {
    check(&cases(
        &["rewrite", "@", "invert-if"],
        include_str!("fixtures/refactoring/invert-if.txt"),
    ));
}

#[test]
fn distributing_a_negation_preserves_behavior() {
    check(&cases(
        &["rewrite", "@", "de-morgan"],
        include_str!("fixtures/refactoring/de-morgan.txt"),
    ));
}

#[test]
fn returning_early_preserves_behavior() {
    check(&cases(
        &["rewrite", "@", "guard-clause"],
        include_str!("fixtures/refactoring/guard-clause.txt"),
    ));
}

#[test]
fn hoisting_a_function_preserves_behavior() {
    check(&cases(
        &["rewrite", "@", "hoist-function"],
        include_str!("fixtures/refactoring/hoist-function.txt"),
    ));
}

#[test]
fn organizing_imports_preserves_behavior() {
    check(&cases(
        &["imports", "@file"],
        include_str!("fixtures/refactoring/imports.txt"),
    ));
}

#[test]
fn removing_a_true_flag_preserves_behavior() {
    check(&cases(
        &["remove-flag", "FLAG", "--value", "true"],
        include_str!("fixtures/refactoring/flag-true.txt"),
    ));
}

#[test]
fn removing_a_false_flag_preserves_behavior() {
    check(&cases(
        &["remove-flag", "FLAG", "--value", "false"],
        include_str!("fixtures/refactoring/flag-false.txt"),
    ));
}

#[test]
fn moving_a_declaration_preserves_behavior() {
    check(&cases(
        &["move", "@"],
        include_str!("fixtures/refactoring/move.txt"),
    ));
}

#[test]
fn restructuring_preserves_behavior() {
    check(&cases(
        &["restructure", "--lang", "@lang"],
        include_str!("fixtures/refactoring/restructure.txt"),
    ));
}

#[test]
fn renaming_preserves_behavior() {
    check(&cases(
        &["rename", "@"],
        include_str!("fixtures/refactoring/rename.txt"),
    ));
}

#[test]
fn changing_a_signature_preserves_behavior() {
    check(&cases(
        &["signature", "@"],
        include_str!("fixtures/refactoring/signature.txt"),
    ));
}
