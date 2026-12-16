mod common;

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Keep,
    Refuse,
}
use Expect::{Keep, Refuse};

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
const INVERT: &[&str] = &["rewrite", "@", "invert-if"];
const MORGAN: &[&str] = &["rewrite", "@", "de-morgan"];
const GUARD: &[&str] = &["rewrite", "@", "guard-clause"];
const HOIST: &[&str] = &["rewrite", "@", "hoist-function"];
const IMPORTS: &[&str] = &["imports", "@file"];
const FLAG_ON: &[&str] = &["remove-flag", "FLAG", "--value", "true"];
const FLAG_OFF: &[&str] = &["remove-flag", "FLAG", "--value", "false"];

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
    let compile = |compiler: &str, args: &[&str]| {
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
        "go" => (Command::new(&program), compile("go", &["build"])),
        "rs" => (
            Command::new(&program),
            compile("rustc", &["--edition", "2021", "-A", "warnings"]),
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
    let mut files: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            format!("//// {name}\n{}", std::fs::read_to_string(path).unwrap())
        })
        .collect()
}

fn failure(case: &Case) -> Option<String> {
    let start = case.source.find("<|").unwrap_or(0);
    let source = case.source.replacen("<|", "", 1);
    let end = source.find("|>").unwrap_or(0);
    let source = source.replacen("|>", "", 1);

    let dir = tempfile::tempdir().unwrap();
    let mut parts = source.split("//// ");
    std::fs::write(dir.path().join(case.file), parts.next().unwrap()).unwrap();
    for part in parts {
        let (name, text) = part.split_once('\n').unwrap();
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let selected = source;
    let source = written(dir.path());
    let before = run(dir.path(), case.file);
    assert!(
        before.contains("exit true"),
        "{}: the original does not run:\n{before}",
        case.name
    );

    let at = format!("{}:{}", case.file, position(&selected, start));
    let range = format!("{at}-{}", position(&selected, end));
    let answer = Command::new(env!("CARGO_BIN_EXE_fr"))
        .args(["--no-cache", "-C"])
        .arg(dir.path())
        .args(case.command.iter().map(|arg| match *arg {
            "@" => at.as_str(),
            "@@" => range.as_str(),
            "@file" => case.file,
            other => other,
        }))
        .arg("--write")
        .output()
        .unwrap();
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
        let nothing_to_do = case.command == IMPORTS && case.expect == Refuse;
        return (!nothing_to_do)
            .then(|| format!("{}: reported success and changed nothing", case.name));
    }
    let after = run(dir.path(), case.file);
    if after != before {
        return Some(format!(
            "{}: CHANGED BEHAVIOR\n{after_source}\nbefore:\n{before}\nafter:\n{after}",
            case.name
        ));
    }
    (case.expect == Refuse).then(|| {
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
    check(&[
        case("py: plain", "a.py", INVERT, Keep,
            "def f(a):\n    <|if|> a:\n        return 1\n    else:\n        return 2\n\nprint(f(True), f(False))\n"),
        case("py: not a number", "a.py", INVERT, Keep,
            "def f(a):\n    <|if|> a < 1:\n        return 'low'\n    else:\n        return 'other'\n\nprint(f(0), f(2), f(float('nan')))\n"),
        case("py: sets compare in part", "a.py", INVERT, Keep,
            "def f(a, b):\n    <|if|> a <= b:\n        return 'inside'\n    else:\n        return 'outside'\n\nprint(f({1}, {2}), f({1}, {1, 2}))\n"),
        case("py: chained comparison", "a.py", INVERT, Keep,
            "def f(a):\n    <|if|> 0 < a < 10:\n        return 'in'\n    else:\n        return 'out'\n\nprint(f(-1), f(5), f(11))\n"),
        case("py: chained equality", "a.py", INVERT, Keep,
            "def f(a, b, c):\n    <|if|> a == b == c:\n        return 'same'\n    else:\n        return 'mixed'\n\nprint(f(1, 1, 1), f(1, 2, 2), f(1, 1, 2), f(1, 2, 3))\n"),
        case("py: choice in the condition", "a.py", INVERT, Keep,
            "def f(a, b):\n    <|if|> a == 1 if b else a == 2:\n        return 'yes'\n    else:\n        return 'no'\n\nprint([f(a, b) for a in (1, 2) for b in (True, False)])\n"),
        case("py: negated side of an or", "a.py", INVERT, Keep,
            "def f(a, b):\n    <|if|> not a or b:\n        return 'yes'\n    else:\n        return 'no'\n\nprint([f(a, b) for a in (True, False) for b in (True, False)])\n"),
        case("py: operator inside a string", "a.py", INVERT, Keep,
            "def f(a):\n    <|if|> a != 'x == y':\n        return 'other'\n    else:\n        return 'same'\n\nprint(f('x == y'), f('z'))\n"),
        case("py: membership", "a.py", INVERT, Keep,
            "def f(a, b):\n    <|if|> a in b:\n        return 'in'\n    else:\n        return 'out'\n\nprint(f(1, [1]), f(2, [1]))\n"),
        case("ts: plain", "a.ts", INVERT, Keep,
            "function f(a: boolean) {\n    <|if|> (a) {\n        return 1;\n    } else {\n        return 2;\n    }\n}\nconsole.log(f(true), f(false));\n"),
        case("ts: not a number", "a.ts", INVERT, Keep,
            "function f(a: number) {\n    <|if|> (a < 1) {\n        return 'low';\n    } else {\n        return 'other';\n    }\n}\nconsole.log(f(0), f(2), f(NaN));\n"),
        case("ts: choice in the condition", "a.ts", INVERT, Keep,
            "function f(a: number, b: boolean) {\n    <|if|> (a > 1 ? b : !b) {\n        return 'yes';\n    } else {\n        return 'no';\n    }\n}\nconsole.log(f(1, true), f(1, false), f(2, true), f(2, false));\n"),
        case("ts: negated side of a comparison", "a.ts", INVERT, Keep,
            "function f(a: any, b: any) {\n    <|if|> (!a == b) {\n        return 'yes';\n    } else {\n        return 'no';\n    }\n}\nconsole.log(f(5, true), f(5, false), f(0, true), f(0, false));\n"),
        case("ts: else holds a loop", "a.ts", INVERT, Refuse,
            "function f(a: boolean) {\n    <|if|> (a) {\n        console.log('yes');\n    } else for (let i = 0; i < 2; i++) {\n        console.log('no', i);\n    }\n}\nf(true);\nf(false);\n"),
        case("ts: else calls with a function", "a.ts", INVERT, Refuse,
            "function f(a: boolean) {\n    <|if|> (a) {\n        console.log('yes');\n    } else [1, 2].forEach((n) => {\n        console.log('no', n);\n    });\n}\nf(true);\nf(false);\n"),
        case("go: initializer", "a.go", INVERT, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc f(n int) int {\n\t<|if|> m := n * 2; m > 4 {\n\t\treturn m\n\t} else {\n\t\treturn -m\n\t}\n}\n\nfunc main() {\n\tfmt.Println(f(1), f(2), f(3))\n}\n"),
        case("go: not a number", "a.go", INVERT, Keep,
            "package main\n\nimport (\n\t\"fmt\"\n\t\"math\"\n)\n\nfunc f(a float64) string {\n\t<|if|> a >= 1 {\n\t\treturn \"high\"\n\t} else {\n\t\treturn \"other\"\n\t}\n}\n\nfunc main() {\n\tfmt.Println(f(0), f(2), f(math.NaN()))\n}\n"),
        case("rs: not a number", "a.rs", INVERT, Keep,
            "fn f(a: f64, b: f64) -> &'static str {\n    <|if|> a < b {\n        \"low\"\n    } else {\n        \"other\"\n    }\n}\nfn main() { println!(\"{} {} {}\", f(0.0, 1.0), f(2.0, 1.0), f(f64::NAN, 1.0)); }\n"),
        case("rs: whole number", "a.rs", INVERT, Keep,
            "fn f(a: i32) -> i32 {\n    <|if|> a > 3 {\n        1\n    } else {\n        2\n    }\n}\nfn main() { println!(\"{} {} {}\", f(2), f(3), f(4)); }\n"),
        case("rs: pattern", "a.rs", INVERT, Refuse,
            "fn f(a: Option<i32>) -> i32 {\n    <|if|> let Some(n) = a {\n        n\n    } else {\n        0\n    }\n}\nfn main() { println!(\"{} {}\", f(Some(3)), f(None)); }\n"),
        case("rs: masked bits", "a.rs", INVERT, Keep,
            "fn f(a: u8) -> i32 {\n    <|if|> a & 1 == 1 && a > 2 {\n        1\n    } else {\n        2\n    }\n}\nfn main() { println!(\"{} {} {}\", f(1), f(2), f(3)); }\n"),
        case("java: not a number", "Main.java", INVERT, Keep,
            "public class Main {\n    static String f(double a) {\n        <|if|> (a < 1) {\n            return \"low\";\n        } else {\n            return \"other\";\n        }\n    }\n    public static void main(String[] args) {\n        System.out.println(f(0) + f(2) + f(Double.NaN));\n    }\n}\n"),
        case("java: choice in the condition", "Main.java", INVERT, Keep,
            "public class Main {\n    static int f(int a, boolean b) {\n        <|if|> (a == 1 ? b : !b) {\n            return 1;\n        } else {\n            return 2;\n        }\n    }\n    public static void main(String[] args) {\n        System.out.println(f(1, true) + \" \" + f(1, false) + \" \" + f(2, true) + \" \" + f(2, false));\n    }\n}\n"),
        case("sh: two commands joined", "a.sh", INVERT, Keep,
            "f() {\n  <|if|> [ \"$1\" = a ] && [ \"$2\" = b ]; then\n    echo yes\n  else\n    echo no\n  fi\n}\nf a b\nf a c\nf c b\nf c c\n"),
        case("sh: elif", "a.sh", INVERT, Refuse,
            "f() {\n  <|if|> [ \"$1\" = a ]; then\n    echo a\n  elif [ \"$1\" = b ]; then\n    echo b\n  else\n    echo c\n  fi\n}\nf a\nf b\nf c\n"),
    ]);
}

#[test]
fn distributing_a_negation_preserves_behavior() {
    check(&[
        case("py: plain", "a.py", MORGAN, Keep,
            "def f(a, b):\n    return <|not|> (a and b)\n\nprint([f(a, b) for a in (True, False) for b in (True, False)])\n"),
        case("py: and before or", "a.py", MORGAN, Keep,
            "def f(a, b, c):\n    return <|not|> (a and b or c)\n\nv = (True, False)\nprint([f(a, b, c) for a in v for b in v for c in v])\n"),
        case("py: or before and", "a.py", MORGAN, Keep,
            "def f(a, b, c):\n    return <|not|> (a or b and c)\n\nv = (True, False)\nprint([f(a, b, c) for a in v for b in v for c in v])\n"),
        case("py: inner negation of a group", "a.py", MORGAN, Keep,
            "def f(a, b, c):\n    return <|not|> (not (a or b) or c)\n\nv = (True, False)\nprint([f(a, b, c) for a in v for b in v for c in v])\n"),
        case("py: value is used", "a.py", MORGAN, Keep,
            "def f(a, b):\n    return <|not|> (not a and b)\n\nprint(f(5, 1), f(0, 1), f(0, 0))\n"),
        case("py: word inside a string", "a.py", MORGAN, Keep,
            "def f(a, b):\n    return <|not|> (a == 'x or y' and b)\n\nprint(f('x or y', True), f('x or y', False), f('z', True))\n"),
        case("ts: plain", "a.ts", MORGAN, Keep,
            "function f(a: boolean, b: boolean) { return <|!|>(a && b); }\nconsole.log(f(true, true), f(true, false), f(false, true));\n"),
        case("ts: and before or", "a.ts", MORGAN, Keep,
            "const v = [true, false];\nfor (const a of v) for (const b of v) for (const c of v) {\n    console.log(<|!|>(a && b || c));\n}\n"),
        case("ts: value is used", "a.ts", MORGAN, Keep,
            "function f(a: any, b: any) { return <|!|>(!a && b); }\nconsole.log(f(5, 1), f(0, 1), f(0, 0));\n"),
        case("ts: not a number", "a.ts", MORGAN, Keep,
            "function f(a: number, b: number) { return <|!|>(a < 1 || b > 1); }\nconsole.log(f(0, 0), f(2, 0), f(NaN, 0), f(NaN, NaN));\n"),
        case("ts: negated side of a comparison", "a.ts", MORGAN, Keep,
            "function f(a: any, b: any, c: any) { return <|!|>(!a == b && c); }\nconsole.log(f(5, true, true), f(5, false, true), f(0, true, true));\n"),
        case("go: and before or", "a.go", MORGAN, Keep,
            "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tv := []bool{true, false}\n\tfor _, a := range v {\n\t\tfor _, b := range v {\n\t\t\tfor _, c := range v {\n\t\t\t\tfmt.Println(<|!|>(a && b || c))\n\t\t\t}\n\t\t}\n\t}\n}\n"),
        case("rs: and before or", "a.rs", MORGAN, Keep,
            "fn f(a: bool, b: bool, c: bool) -> bool { <|!|>(a && b || c) }\nfn main() {\n    for n in 0..8 { println!(\"{}\", f(n & 1 == 1, n & 2 == 2, n & 4 == 4)); }\n}\n"),
        case("rs: cast", "a.rs", MORGAN, Keep,
            "fn f(a: bool, b: bool) -> i32 { <|!|>(a && b) as i32 }\nfn main() { println!(\"{} {}\", f(true, true), f(true, false)); }\n"),
        case("java: and before or", "Main.java", MORGAN, Keep,
            "public class Main {\n    static boolean f(boolean a, boolean b, boolean c) {\n        return <|!|>(a && b || c);\n    }\n    public static void main(String[] args) {\n        for (int n = 0; n < 8; n++) {\n            System.out.println(f((n & 1) == 1, (n & 2) == 2, (n & 4) == 4));\n        }\n    }\n}\n"),
    ]);
}

#[test]
fn returning_early_preserves_behavior() {
    check(&[
        case("py: plain", "a.py", GUARD, Keep,
            "def f(a):\n    print('start')\n    <|if|> a:\n        print('yes')\n\nf(True)\nf(False)\n"),
        case("py: inside a longer branch", "a.py", GUARD, Refuse,
            "def f(a, b):\n    if a:\n        <|if|> b:\n            print('both')\n    print('done')\n\nf(True, False)\nf(True, True)\n"),
        case("py: inside a last branch", "a.py", GUARD, Keep,
            "def f(a, b):\n    print('start')\n    if a:\n        <|if|> b:\n            print('both')\n\nf(True, False)\nf(True, True)\n"),
        case("py: outside a function", "a.py", GUARD, Refuse,
            "a = False\n<|if|> a:\n    print('yes')\n"),
        case("py: in a loop", "a.py", GUARD, Keep,
            "for n in range(4):\n    <|if|> n % 2:\n        print(n)\nprint('done')\n"),
        case("py: branch inside a loop", "a.py", GUARD, Refuse,
            "for n in range(4):\n    if n > 1:\n        <|if|> n % 2:\n            print(n)\n    print('after', n)\n"),
        case("py: try with an else", "a.py", GUARD, Refuse,
            "def f(a):\n    try:\n        <|if|> a:\n            print('yes')\n    except ValueError:\n        print('bad')\n    else:\n        print('fine')\n\nf(True)\nf(False)\n"),
        case("py: loop with an else", "a.py", GUARD, Refuse,
            "def f(a):\n    for n in range(2):\n        print(n)\n    else:\n        <|if|> a:\n            print('yes')\n\nf(True)\nf(False)\n"),
        case("py: long string", "a.py", GUARD, Keep,
            "def f(a):\n    <|if|> a:\n        print('''one\n        two\n            three''')\n\nf(True)\nf(False)\n"),
        case("ts: plain", "a.ts", GUARD, Keep,
            "function f(a: boolean) {\n    console.log('start');\n    <|if|> (a) {\n        console.log('yes');\n    }\n}\nf(true);\nf(false);\n"),
        case("ts: callback", "a.ts", GUARD, Keep,
            "[1, 2, 3].forEach((n) => {\n    <|if|> (n > 1) {\n        console.log(n);\n    }\n});\n"),
        case("ts: name hidden by the branch", "a.ts", GUARD, Refuse,
            "function f(a: number) {\n    const n = a + 1;\n    <|if|> (n > 1) {\n        const n = 5;\n        console.log(n);\n    }\n}\nf(0);\nf(3);\n"),
        case("ts: parameter hidden by the branch", "a.ts", GUARD, Refuse,
            "function f(n: number) {\n    <|if|> (n > 1) {\n        const n = 5;\n        console.log(n);\n    }\n}\nf(0);\nf(3);\n"),
        case("ts: long string", "a.ts", GUARD, Keep,
            "function f(a: boolean) {\n    <|if|> (a) {\n        console.log(`one\n        two`);\n    }\n}\nf(true);\nf(false);\n"),
        case("ts: switch", "a.ts", GUARD, Refuse,
            "function f(a: number) {\n    switch (a) {\n        case 1: {\n            <|if|> (a > 5) {\n                console.log('big');\n            }\n        }\n        case 2:\n            console.log('fell');\n    }\n}\nf(1);\nf(2);\n"),
        case("go: initializer", "a.go", GUARD, Refuse,
            "package main\n\nimport \"fmt\"\n\nfunc f(n int) {\n\t<|if|> m := n * 2; m > 4 {\n\t\tfmt.Println(m)\n\t}\n}\n\nfunc main() {\n\tf(1)\n\tf(3)\n}\n"),
        case("go: name reused by the branch", "a.go", GUARD, Refuse,
            "package main\n\nimport \"fmt\"\n\nfunc f(n int) {\n\tm := 1\n\tdefer func() { fmt.Println(\"m\", m) }()\n\t<|if|> n > 1 {\n\t\tm, k := 2, 3\n\t\tfmt.Println(m, k)\n\t}\n}\n\nfunc main() {\n\tf(1)\n\tf(3)\n}\n"),
        case("go: branch before more work", "a.go", GUARD, Refuse,
            "package main\n\nimport \"fmt\"\n\nfunc f(a, b bool) {\n\tif a {\n\t\tif_b := b\n\t\t<|if|> if_b {\n\t\t\tfmt.Println(\"both\")\n\t\t}\n\t}\n\tfmt.Println(\"done\")\n}\n\nfunc main() {\n\tf(true, false)\n\tf(true, true)\n}\n"),
        case("rs: plain", "a.rs", GUARD, Keep,
            "fn f(a: bool) {\n    println!(\"start\");\n    <|if|> a {\n        println!(\"yes\");\n    }\n}\nfn main() { f(true); f(false); }\n"),
        case("rs: branch before more work", "a.rs", GUARD, Refuse,
            "fn f(a: bool, b: bool) {\n    if a {\n        <|if|> b {\n            println!(\"both\");\n        }\n    }\n    println!(\"done\");\n}\nfn main() { f(true, true); f(true, false); }\n"),
        case("rs: pattern", "a.rs", GUARD, Refuse,
            "fn f(a: Option<i32>) {\n    <|if|> let Some(n) = a {\n        println!(\"{n}\");\n    }\n}\nfn main() { f(Some(1)); f(None); }\n"),
        case("java: plain", "Main.java", GUARD, Keep,
            "public class Main {\n    static void f(boolean a) {\n        <|if|> (a) {\n            System.out.println(\"yes\");\n        }\n    }\n    public static void main(String[] args) {\n        f(true);\n        f(false);\n    }\n}\n"),
        case("java: lambda in a loop", "Main.java", GUARD, Keep,
            "public class Main {\n    public static void main(String[] args) {\n        for (int i = 0; i < 2; i++) {\n            java.util.function.IntConsumer show = n -> {\n                <|if|> (n > 0) {\n                    System.out.println(n);\n                }\n            };\n            show.accept(i);\n        }\n    }\n}\n"),
        case("sh: function", "a.sh", GUARD, Keep,
            "f() {\n  echo start\n  <|if|> [ \"$1\" = a ]; then\n    echo yes\n  fi\n}\nf a\nf b\n"),
        case("sh: script", "a.sh", GUARD, Refuse,
            "<|if|> [ \"$1\" = a ]; then\n  echo yes\nfi\n"),
        case("sh: here document", "a.sh", GUARD, Keep,
            "f() {\n  <|if|> [ \"$1\" = a ]; then\n    cat <<END\n    one\n  two\nEND\n  fi\n}\nf a\nf b\n"),
    ]);
}

#[test]
fn hoisting_a_function_preserves_behavior() {
    check(&[
        case("rs: plain", "a.rs", HOIST, Keep,
            "fn f() -> i32 {\n    fn <|two|>() -> i32 {\n        2\n    }\n    two() + 1\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("rs: uses a local constant", "a.rs", HOIST, Refuse,
            "fn f() -> i32 {\n    const N: i32 = 4;\n    fn <|two|>() -> i32 {\n        N * 2\n    }\n    two() + 1\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("rs: local constant hides another", "a.rs", HOIST, Refuse,
            "const N: i32 = 100;\nfn f() -> i32 {\n    const N: i32 = 4;\n    fn <|two|>() -> i32 {\n        N * 2\n    }\n    two() + N\n}\nfn main() { println!(\"{} {}\", f(), N); }\n"),
        case("rs: inside a module", "a.rs", HOIST, Keep,
            "mod inner {\n    pub fn f() -> i32 {\n        fn <|two|>() -> i32 {\n            2\n        }\n        two() + 1\n    }\n}\nfn main() { println!(\"{}\", inner::f()); }\n"),
        case("rs: method", "a.rs", HOIST, Refuse,
            "struct A(i32);\nimpl A {\n    fn <|get|>(&self) -> i32 {\n        self.0\n    }\n}\nfn main() { println!(\"{}\", A(3).get()); }\n"),
        case("rs: hides a glob import", "a.rs", HOIST, Refuse,
            "mod lib {\n    pub fn two() -> i32 { 20 }\n}\nuse lib::*;\nfn f() -> i32 {\n    fn <|two|>() -> i32 {\n        2\n    }\n    two() + 1\n}\nfn main() { println!(\"{} {}\", f(), two()); }\n"),
        case("rs: attribute travels", "a.rs", HOIST, Keep,
            "fn f() -> i32 {\n    #[inline(never)]\n    fn <|two|>() -> i32 {\n        2\n    }\n    let n = two();\n    n + 1\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("rs: long string", "a.rs", HOIST, Keep,
            "fn f() {\n    fn <|two|>() {\n        println!(\"one\n    two\");\n    }\n    two();\n}\nfn main() { f(); }\n"),
    ]);
}

#[test]
fn organizing_imports_preserves_behavior() {
    check(&[
        case("py: unused standard module", "a.py", IMPORTS, Keep,
            "import os\nimport sys\n\nprint(sys.maxsize > 0)\n"),
        case("py: future import stays first", "a.py", IMPORTS, Keep,
            "from __future__ import annotations\nfrom Zed import z\nimport os\n\nprint(z, os.sep)\n//// Zed.py\nz = 1\n"),
        case("py: unused module that registers", "a.py", IMPORTS, Refuse,
            "import os\nimport plugin\n\nprint('main')\n//// plugin.py\nprint('plugin loaded')\n"),
        case("py: unused module that loads another", "a.py", IMPORTS, Refuse,
            "import plugin\n\nprint('main')\n//// plugin.py\nimport deeper\n\ndef f():\n    return 1\n//// deeper.py\nprint('deeper loaded')\n"),
        case("py: modules that run in order", "a.py", IMPORTS, Refuse,
            "import second\nimport first\n\nprint(first.n, second.n)\n//// first.py\nprint('first')\nn = 1\n//// second.py\nprint('second')\nn = 2\n"),
        case("py: the later name wins", "a.py", IMPORTS, Refuse,
            "from second import n\nfrom first import n\n\nprint(n)\n//// first.py\nn = 1\n//// second.py\nn = 2\n"),
        case("py: a star hides a name", "a.py", IMPORTS, Refuse,
            "from second import n\nfrom first import *\n\nprint(n)\n//// first.py\nn = 1\n//// second.py\nn = 2\n"),
        case("py: imported through this file", "a.py", IMPORTS, Refuse,
            "import os\nimport holder\n\nprint(holder.sep)\n//// holder.py\nfrom os import sep\n"),
        case("py: optional module", "a.py", IMPORTS, Refuse,
            "try:\n    import missing_module\n    found = True\nexcept ImportError:\n    found = False\n\nprint(found)\n"),
        case("py: two plain modules sort", "a.py", IMPORTS, Keep,
            "import second\nimport first\n\nprint(first.n, second.n)\n//// first.py\nn = 1\n//// second.py\nn = 2\n"),
        case("py: part of a statement", "a.py", IMPORTS, Keep,
            "from first import a, b\n\nprint(b)\n//// first.py\na = 1\nb = 2\n"),
        case("ts: unused plain module", "a.ts", IMPORTS, Keep,
            "import { a } from './first.ts';\nimport { b } from './second.ts';\n\nconsole.log(b);\n//// first.ts\nexport const a = 1;\n//// second.ts\nexport const b = 2;\n"),
        case("ts: unused module that registers", "a.ts", IMPORTS, Refuse,
            "import { a } from './first.ts';\n\nconsole.log('main');\n//// first.ts\nconsole.log('first loaded');\nexport const a = 1;\n"),
        case("ts: modules that run in order", "a.ts", IMPORTS, Refuse,
            "import { b } from './second.ts';\nimport { a } from './first.ts';\n\nconsole.log(a, b);\n//// first.ts\nconsole.log('first');\nexport const a = 1;\n//// second.ts\nconsole.log('second');\nexport const b = 2;\n"),
        case("ts: a bare import runs first", "a.ts", IMPORTS, Refuse,
            "import './setup.ts';\nimport { a } from './first.ts';\n\nconsole.log(a);\n//// first.ts\nexport const a = (globalThis as any).ready;\n//// setup.ts\n(globalThis as any).ready = 'ready';\n"),
        case("go: unused and unsorted", "a.go", IMPORTS, Keep,
            "package main\n\nimport (\n\t\"strings\"\n\t\"fmt\"\n)\n\nfunc main() {\n\tfmt.Println(strings.ToUpper(\"a\"))\n}\n"),
        case("rs: unsorted", "a.rs", IMPORTS, Keep,
            "use std::fmt::Write;\nuse std::collections::HashMap;\n\nfn main() {\n    let mut out = String::new();\n    let m: HashMap<i32, i32> = HashMap::new();\n    write!(out, \"{}\", m.len()).unwrap();\n    println!(\"{out}\");\n}\n"),
        case("java: unused and unsorted", "Main.java", IMPORTS, Keep,
            "import java.util.Map;\nimport java.util.List;\nimport java.util.ArrayList;\n\npublic class Main {\n    public static void main(String[] args) {\n        List<Integer> out = new ArrayList<>();\n        System.out.println(out.size());\n    }\n}\n"),
    ]);
}

#[test]
fn removing_a_true_flag_preserves_behavior() {
    check(&[
        case("py: plain", "a.py", FLAG_ON, Keep,
            "FLAG = True\n\ndef f():\n    if FLAG:\n        return 1\n    else:\n        return 2\n\nprint(f())\n"),
        case("py: long string", "a.py", FLAG_ON, Keep,
            "FLAG = True\n\ndef f():\n    if FLAG:\n        return '''one\n        two\n            three'''\n    return ''\n\nprint(f())\n"),
        case("py: generator", "a.py", FLAG_ON, Keep,
            "FLAG = True\n\ndef f():\n    if FLAG:\n        return\n    yield 1\n\nprint(list(f()))\n"),
        case("py: named argument", "a.py", FLAG_ON, Keep,
            "FLAG = True\n\ndef f(FLAG):\n    return FLAG\n\nif FLAG:\n    print(f(FLAG=3))\n"),
        case("py: changed later", "a.py", FLAG_ON, Refuse,
            "FLAG = True\n\ndef off():\n    global FLAG\n    FLAG = False\n\ndef f():\n    if FLAG:\n        return 1\n    return 2\n\noff()\nprint(f())\n"),
        case("py: argument with an effect", "a.py", FLAG_ON, Refuse,
            "def say():\n    print('asked')\n\ndef FLAG(a):\n    return True\n\nif FLAG(say()):\n    print('on')\n"),
        case("ts: plain", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfunction f() {\n    if (FLAG) {\n        return 1;\n    }\n    return 2;\n}\nconsole.log(f());\n"),
        case("ts: branch hides a name", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfunction f() {\n    const n = 1;\n    if (FLAG) {\n        const n = 2;\n        console.log(n);\n    }\n    console.log(n);\n}\nf();\n"),
        case("ts: helper below a return", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfunction f() {\n    if (FLAG) {\n        return help();\n    }\n    function help() { return 3; }\n}\nconsole.log(f());\n"),
        case("ts: short property", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nconst all = { FLAG };\nif (FLAG) {\n    console.log(all);\n}\n"),
        case("ts: last link of a chain", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfunction f(a: boolean) {\n    if (a) {\n        console.log('a');\n    } else if (FLAG) {\n        console.log('b');\n        console.log('c');\n    }\n}\nf(true);\nf(false);\n"),
        case("ts: body of a loop", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfor (let i = 0; i < 2; i++)\n    if (FLAG) {\n        console.log('b');\n        console.log('c');\n    }\n"),
        case("ts: no braces", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nfunction f() {\n    if (FLAG) return 1;\n    return 2;\n}\nconsole.log(f());\n"),
        case("ts: long string", "a.ts", FLAG_ON, Keep,
            "const FLAG = true;\nif (FLAG) {\n    console.log(`one\n    two`);\n}\n"),
        case("go: initializer", "a.go", FLAG_ON, Keep,
            "package main\n\nimport \"fmt\"\n\nconst FLAG = true\n\nfunc next() int {\n\tfmt.Println(\"next\")\n\treturn 1\n}\n\nfunc main() {\n\tif n := next(); FLAG {\n\t\tfmt.Println(n)\n\t}\n\tif FLAG {\n\t\tfmt.Println(\"on\")\n\t}\n}\n"),
        case("go: branch hides a name", "a.go", FLAG_ON, Keep,
            "package main\n\nimport \"fmt\"\n\nconst FLAG = true\n\nfunc main() {\n\tn := 1\n\tif FLAG {\n\t\tn := 2\n\t\tfmt.Println(n)\n\t}\n\tfmt.Println(n)\n}\n"),
        case("go: last link of a chain", "a.go", FLAG_ON, Keep,
            "package main\n\nimport \"fmt\"\n\nconst FLAG = true\n\nfunc f(a bool) {\n\tif a {\n\t\tfmt.Println(\"a\")\n\t} else if FLAG {\n\t\tfmt.Println(\"b\")\n\t\tfmt.Println(\"c\")\n\t}\n}\n\nfunc main() {\n\tf(true)\n\tf(false)\n}\n"),
        case("rs: plain", "a.rs", FLAG_ON, Keep,
            "const FLAG: bool = true;\nfn f() -> i32 {\n    if FLAG {\n        1\n    } else {\n        2\n    }\n}\nfn main() { println!(\"{}\", f()); }\n"),
        case("rs: branch hides a name", "a.rs", FLAG_ON, Keep,
            "const FLAG: bool = true;\nfn main() {\n    let n = 1;\n    if FLAG {\n        let n = 2;\n        println!(\"{n}\");\n    }\n    println!(\"{n}\");\n}\n"),
        case("rs: value released at the end", "a.rs", FLAG_ON, Keep,
            "const FLAG: bool = true;\nstruct Guard;\nimpl Drop for Guard {\n    fn drop(&mut self) { println!(\"released\"); }\n}\nfn main() {\n    if FLAG {\n        let _guard = Guard;\n        println!(\"work\");\n    }\n    println!(\"after\");\n}\n"),
        case("rs: value with steps", "a.rs", FLAG_ON, Keep,
            "const FLAG: bool = true;\nfn main() {\n    let n = if FLAG {\n        let a = 2;\n        a * 3\n    } else {\n        0\n    };\n    println!(\"{n}\");\n}\n"),
        case("rs: last call without a semicolon", "a.rs", FLAG_ON, Keep,
            "const FLAG: bool = true;\nfn say(n: i32) { println!(\"{n}\"); }\nfn main() {\n    if FLAG {\n        say(1)\n    }\n    say(2);\n}\n"),
        case("java: no braces", "Main.java", FLAG_ON, Keep,
            "public class Main {\n    static final boolean FLAG = true;\n    static int f() {\n        if (FLAG) return 1;\n        return 2;\n    }\n    public static void main(String[] args) {\n        System.out.println(f());\n    }\n}\n"),
        case("java: branch reuses a later name", "Main.java", FLAG_ON, Keep,
            "public class Main {\n    static final boolean FLAG = true;\n    public static void main(String[] args) {\n        if (FLAG) {\n            int n = 2;\n            System.out.println(n);\n        }\n        int n = 1;\n        System.out.println(n);\n    }\n}\n"),
        case("java: last link of a chain", "Main.java", FLAG_ON, Keep,
            "public class Main {\n    static final boolean FLAG = true;\n    static void f(boolean a) {\n        if (a) {\n            System.out.println(\"a\");\n        } else if (FLAG) {\n            System.out.println(\"b\");\n            System.out.println(\"c\");\n        }\n    }\n    public static void main(String[] args) {\n        f(true);\n        f(false);\n    }\n}\n"),
        case("sh: here document", "a.sh", FLAG_ON, Keep,
            "FLAG=true\nif [ \"$FLAG\" = true ]; then\n  cat <<END\n  one\n    two\nEND\nfi\n"),
    ]);
}

#[test]
fn removing_a_false_flag_preserves_behavior() {
    check(&[
        case("py: plain", "a.py", FLAG_OFF, Keep,
            "FLAG = False\n\ndef f():\n    if FLAG:\n        return 1\n    return 2\n\nprint(f())\n"),
        case("py: elif", "a.py", FLAG_OFF, Keep,
            "FLAG = False\n\ndef f(a):\n    if FLAG:\n        return 1\n    elif a > 2:\n        return 2\n    else:\n        return 3\n\nprint(f(1), f(5))\n"),
        case("py: only statement", "a.py", FLAG_OFF, Keep,
            "FLAG = False\n\ndef f():\n    if FLAG:\n        print('on')\n\nprint(f())\n"),
        case("py: constant that runs code", "a.py", FLAG_OFF, Keep,
            "FLAG = False\n\ndef connect():\n    print('connected')\n    return 1\n\nLINK = connect()\n\ndef f():\n    if FLAG:\n        return LINK\n    return 2\n\nprint(f())\n"),
        case("py: unrelated unused import", "a.py", FLAG_OFF, Keep,
            "import json\nimport plugin\n\nFLAG = False\n\nif FLAG:\n    print(json.dumps(1))\nprint('main')\n//// plugin.py\nprint('plugin loaded')\n"),
        case("ts: else if", "a.ts", FLAG_OFF, Keep,
            "const FLAG = false;\nfunction f(a: number) {\n    if (FLAG) {\n        return 1;\n    } else if (a > 2) {\n        return 2;\n    } else {\n        return 3;\n    }\n}\nconsole.log(f(1), f(5));\n"),
        case("ts: middle of a chain", "a.ts", FLAG_OFF, Keep,
            "const FLAG = false;\nfunction f(a: number) {\n    if (a > 5) {\n        console.log('big');\n    } else if (FLAG) {\n        console.log('flag');\n    } else {\n        console.log('one');\n        console.log('two');\n    }\n}\nf(1);\nf(9);\n"),
        case("ts: end of a chain", "a.ts", FLAG_OFF, Keep,
            "const FLAG = false;\nfunction f(a: number) {\n    if (a > 5) {\n        console.log('big');\n    } else if (FLAG) {\n        console.log('flag');\n    }\n    console.log('after');\n}\nf(1);\nf(9);\n"),
        case("ts: body of a loop", "a.ts", FLAG_OFF, Keep,
            "const FLAG = false;\nfor (let i = 0; i < 2; i++)\n    if (FLAG) console.log('on');\nconsole.log('after');\n"),
        case("ts: two constants declared together", "a.ts", FLAG_OFF, Keep,
            "const FLAG = false;\nconst low = 1, high = 2;\nif (FLAG) {\n    console.log(low);\n}\nconsole.log(high);\n"),
        case("go: else if", "a.go", FLAG_OFF, Keep,
            "package main\n\nimport \"fmt\"\n\nconst FLAG = false\n\nfunc f(a int) int {\n\tif FLAG {\n\t\treturn 1\n\t} else if a > 2 {\n\t\treturn 2\n\t}\n\treturn 3\n}\n\nfunc main() {\n\tfmt.Println(f(1), f(5))\n}\n"),
        case("go: end of a chain", "a.go", FLAG_OFF, Keep,
            "package main\n\nimport \"fmt\"\n\nconst FLAG = false\n\nfunc f(a int) {\n\tif a > 2 {\n\t\tfmt.Println(\"big\")\n\t} else if FLAG {\n\t\tfmt.Println(\"flag\")\n\t}\n\tfmt.Println(\"after\")\n}\n\nfunc main() {\n\tf(1)\n\tf(5)\n}\n"),
        case("rs: else if", "a.rs", FLAG_OFF, Keep,
            "const FLAG: bool = false;\nfn f(a: i32) -> i32 {\n    if FLAG {\n        1\n    } else if a > 2 {\n        2\n    } else {\n        3\n    }\n}\nfn main() { println!(\"{} {}\", f(1), f(5)); }\n"),
        case("rs: middle of a chain", "a.rs", FLAG_OFF, Keep,
            "const FLAG: bool = false;\nfn f(a: i32) -> i32 {\n    if a > 5 {\n        1\n    } else if FLAG {\n        2\n    } else {\n        let b = a * 2;\n        b + 1\n    }\n}\nfn main() { println!(\"{} {}\", f(1), f(9)); }\n"),
        case("java: else if", "Main.java", FLAG_OFF, Keep,
            "public class Main {\n    static final boolean FLAG = false;\n    static int f(int a) {\n        if (FLAG) {\n            return 1;\n        } else if (a > 2) {\n            return 2;\n        }\n        return 3;\n    }\n    public static void main(String[] args) {\n        System.out.println(f(1) + \" \" + f(5));\n    }\n}\n"),
        case("java: middle of a chain", "Main.java", FLAG_OFF, Keep,
            "public class Main {\n    static final boolean FLAG = false;\n    static void f(int a) {\n        if (a > 5) {\n            System.out.println(\"big\");\n        } else if (FLAG) {\n            System.out.println(\"flag\");\n        } else {\n            System.out.println(\"one\");\n            System.out.println(\"two\");\n        }\n    }\n    public static void main(String[] args) {\n        f(1);\n        f(9);\n    }\n}\n"),
        case("sh: only statement", "a.sh", FLAG_OFF, Keep,
            "FLAG=false\nf() {\n  if [ \"$FLAG\" = true ]; then\n    echo on\n  fi\n}\nf\necho done\n"),
    ]);
}
