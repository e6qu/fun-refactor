//! Translating a file into another programming language.

mod common;

use fun_refactor::lang::Language;
use fun_refactor::transpile;

fn translate(files: &[(&str, &str)], from: &str, to: Language) -> (String, transpile::Fidelity) {
    let (_tmp, root) = common::tree(files);
    let plan = transpile::plan(&root.join(from), to).expect("a translation");
    (plan.output.clone(), plan.fidelity)
}

const RUST_SOURCE: &str = "\
/// Whether a store accepts this reading.
pub fn validate(sensor: String, celsius: f64, limit: f64) -> bool {
    if celsius > limit {
        return false;
    }
    return true;
}

pub struct Reading {
    pub sensor: String,
    pub celsius: f64,
}
";

#[test]
fn a_signature_survives_the_crossing() {
    // The whole promise in one test: every parameter, in order, with its type, and
    // the return type, in the target's spelling and nothing else changed.
    for (target, expected) in [
        (
            Language::Python,
            "def validate(sensor: str, celsius: float, limit: float) -> bool:",
        ),
        (
            Language::Go,
            "func Validate(sensor string, celsius float64, limit float64) bool {",
        ),
        (
            Language::TypeScript,
            "export function validate(sensor: string, celsius: number, limit: number): boolean {",
        ),
    ] {
        let (output, fidelity) = translate(&[("a.rs", RUST_SOURCE)], "a.rs", target);
        assert!(
            output.contains(expected),
            "{target} should carry the signature exactly.\nwanted: {expected}\ngot:\n{output}"
        );
        assert_eq!(
            fidelity.signatures_complete, 1,
            "{target}: every type in this signature is one the IR knows"
        );
    }
}

#[test]
fn qualified_and_optional_callback_types_survive_typescript() {
    let source = "\
pub fn install(
    admitted: impl Fn(&[(Option<crate::model::SymbolId>, crate::model::Confidence)]) -> bool,
    progress: Option<&dyn Fn(usize, usize)>,
) {}
";
    let (typescript, fidelity) = translate(&[("a.rs", source)], "a.rs", Language::TypeScript);
    assert_eq!(fidelity.signatures_complete, 1, "got:\n{typescript}");
    assert!(
        typescript.contains(
            "admitted: (a0: [crate.model.SymbolId | null, crate.model.Confidence][]) => boolean"
        ),
        "qualified paths must remain callback parameter types:\n{typescript}"
    );
    assert!(
        typescript.contains("progress: ((a0: number, a1: number) => void) | null"),
        "the union must contain the callback rather than its result:\n{typescript}"
    );

    let (rust, _) = translate(&[("a.ts", typescript.as_str())], "a.ts", Language::Rust);
    assert!(
        rust.contains(
            "admitted: impl Fn(Vec<(Option<crate::model::SymbolId>, crate::model::Confidence)>) -> bool"
        ),
        "got:\n{rust}"
    );
    assert!(
        rust.contains("progress: Option<impl Fn(f64, f64) -> ()>"),
        "got:\n{rust}"
    );
}

#[test]
fn a_record_is_written_the_way_the_target_writes_records() {
    // Idiom, not transliteration: a dataclass in Python, a struct in Go, an interface in
    // TypeScript, each being that language's named product.
    let (python, _) = translate(&[("a.rs", RUST_SOURCE)], "a.rs", Language::Python);
    assert!(python.contains("@dataclass"), "got:\n{python}");
    assert!(python.contains("class Reading:"), "got:\n{python}");
    assert!(python.contains("sensor: str"), "got:\n{python}");

    let (go, _) = translate(&[("a.rs", RUST_SOURCE)], "a.rs", Language::Go);
    assert!(go.contains("type Reading struct {"), "got:\n{go}");
    assert!(go.contains("Sensor string"), "got:\n{go}");

    let (ts, _) = translate(&[("a.rs", RUST_SOURCE)], "a.rs", Language::TypeScript);
    assert!(ts.contains("interface Reading {"), "got:\n{ts}");
    assert!(ts.contains("sensor: string;"), "got:\n{ts}");
}

#[test]
fn control_flow_and_bindings_carry() {
    let source = "\
def total(values: list[int]) -> int:
    result = 0
    for value in values:
        if value > 0:
            result = result + value
        else:
            continue
    return result
";
    let (rust, fidelity) = translate(&[("a.py", source)], "a.py", Language::Rust);
    for wanted in [
        "fn total(values: Vec<i64>) -> i64 {",
        // Cloning each element keeps the list and binds a value: a borrowed
        // element compares against no literal and adds to no total.
        "for value in values.iter().cloned() {",
        "if value > 0 {",
        "} else {",
        "continue;",
        "return result;",
    ] {
        assert!(rust.contains(wanted), "missing `{wanted}` in:\n{rust}");
    }
    assert_eq!(
        fidelity.carried_verbatim, 0,
        "nothing in this function needs carrying:\n{rust}"
    );
}

#[test]
fn what_cannot_be_translated_is_in_the_output_verbatim() {
    // The other half of the promise.
    let source = "\
pub fn shout(names: Vec<String>) -> Vec<String> {
    let loud: Vec<String> = names.iter().map(|n| { n.to_uppercase() }).collect();
    return loud;
}
";
    let (python, fidelity) = translate(&[("a.rs", source)], "a.rs", Language::Python);
    assert!(fidelity.carried_verbatim > 0, "got:\n{python}");
    assert!(
        python.contains(transpile::MARKER),
        "carried code must be marked:\n{python}"
    );
    assert!(
        python.contains("names.iter().map(|n| { n.to_uppercase() }).collect()"),
        "the original must be in the file, and not only counted:\n{python}"
    );
    // And the signature still crossed, which is the point of translating at all.
    assert!(
        python.contains("def shout(names: list[str]) -> list[str]:"),
        "got:\n{python}"
    );
}

#[test]
fn an_interpolated_string_keeps_interpolating() {
    // `f"{c} below"` flattened to the literal text `{c} below` is a wrong answer.
    let source = "\
def describe(celsius: float) -> str:
    return f\"{celsius} below the floor\"
";
    for (target, expected, import) in [
        (
            Language::Go,
            "fmt.Sprintf(\"%v below the floor\", frShowFloat(celsius))",
            "import \"fmt\"",
        ),
        (Language::TypeScript, "(celsius)} below the floor`", "${"),
        (
            Language::Rust,
            "format!(\"{} below the floor\", ",
            "celsius",
        ),
    ] {
        let (output, _) = translate(&[("a.py", source)], "a.py", target);
        assert!(
            output.contains(expected) && output.contains(import),
            "{target} should interpolate.\nwanted: {expected} and {import}\ngot:\n{output}"
        );
        // And never as literal text with the braces still in it.
        let literal: Vec<&str> = output
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .filter(|l| l.contains("{celsius}") && !l.contains("${celsius}"))
            .collect();
        assert!(
            literal.is_empty(),
            "{target} left the interpolation as text: {literal:?}"
        );
    }
}

#[test]
fn typed_python_and_typed_typescript_round_trip() {
    // The pair this is best at, and the one worth stating a standard for: a typed
    // Python module through TypeScript and back should lose nothing.
    let source = "\
from dataclasses import dataclass


@dataclass
class User:
    name: str
    email: str | None
    tags: list[str]


def active_names(users: list[User]) -> list[str]:
    names = [u.name for u in users if u.email is not None]
    return names


async def fetch(url: str, timeout: float = 5.0) -> dict[str, str]:
    result = {\"url\": url}
    return result
";
    let (typescript, forward) = translate(&[("a.py", source)], "a.py", Language::TypeScript);
    assert_eq!(
        forward.carried_verbatim, 0,
        "nothing here should need carrying:\n{typescript}"
    );
    for wanted in [
        "export interface User {",
        "email: string | null;",
        "tags: string[];",
        "export function activeNames(users: User[]): string[] {",
        "users.filter((u) => u.email !== null).map((u) => u.name)",
        "export async function fetch(url: string, timeout: number = 5.0): Promise<Record<string, string>> {",
    ] {
        assert!(typescript.contains(wanted), "missing `{wanted}`:\n{typescript}");
    }

    // And back, which is where a lossy step shows.
    let (python, back) = translate(&[("b.ts", typescript.as_str())], "b.ts", Language::Python);
    assert_eq!(
        back.carried_verbatim, 0,
        "the return trip should lose nothing either:\n{python}"
    );
    for wanted in [
        "@dataclass",
        "class User:",
        "email: str | None",
        "tags: list[str]",
        "def active_names(users: list[User]) -> list[str]:",
        "[u.name for u in users if u.email is not None]",
        "async def fetch(url: str, timeout: float = 5.0) -> dict[str, str]:",
    ] {
        assert!(python.contains(wanted), "missing `{wanted}`:\n{python}");
    }
}

#[test]
fn a_foreign_type_is_never_renamed_to_suit_the_target() {
    // `Reading` is a real type somewhere.
    let source = "pub fn first(items: Vec<HttpResponse>) -> HttpResponse {\n    todo!()\n}\n";
    for target in [Language::Python, Language::Go, Language::TypeScript] {
        let (output, fidelity) = translate(&[("a.rs", source)], "a.rs", target);
        assert!(
            output.contains("HttpResponse"),
            "{target} renamed a foreign type:\n{output}"
        );
        assert_eq!(
            fidelity.signatures_with_foreign_types, 1,
            "{target} must count a signature it cannot fully check"
        );
    }
}

#[test]
fn screaming_snake_constants_keep_their_words() {
    let source = "MIN_CELSIUS = -80.0\n";
    let (go, _) = translate(&[("a.py", source)], "a.py", Language::Go);
    assert!(
        go.contains("MinCelsius"),
        "`MIN_CELSIUS` must not become `MINCELSIUS`:\n{go}"
    );
}

#[test]
fn every_output_parses_as_the_language_it_claims_to_be() {
    // The strongest check available without a compiler: whatever comes out must be a
    // file the target's own grammar accepts.
    let sources = [
        ("a.rs", RUST_SOURCE),
        (
            "b.py",
            "def f(x: int) -> int:\n    \"\"\"Doc.\"\"\"\n    y = x + 1\n    return y\n",
        ),
        (
            "c.go",
            "package main\n\n// Add two things.\nfunc Add(a int, b int) int {\n\treturn a + b\n}\n",
        ),
        (
            "d.ts",
            "export function add(a: number, b: number): number {\n  return a + b;\n}\n",
        ),
        (
            "E.java",
            "public class E {\n    /** Add two things. */\n    public int add(int a, int b) {\n             \treturn a + b;\n    }\n}\n",
        ),
        (
            "f.zig",
            "/// Add two things.\npub fn add(a: i64, b: i64) i64 {\n    return a + b;\n}\n",
        ),
        (
            "g.sh",
            "# Add two things.\nadd() {\n    local a=\"$1\"\n    local b=\"$2\"\n    \
             echo $(( a + b ))\n}\n",
        ),
        (
            "h.lean",
            "-- Add two things.\ndef add (a : Int) (b : Int) : Int := a + b\n",
        ),
    ];
    let (_tmp, root) = common::tree(&sources);
    let parsers = fun_refactor::parse::Parsers::new();

    let mut checked = 0;
    for (name, _) in sources {
        let from = fun_refactor::lang::detect(&root.join(name)).unwrap();
        for to in transpile::WRITABLE {
            if *to == from {
                continue;
            }
            let plan = transpile::plan(&root.join(name), *to)
                .unwrap_or_else(|e| panic!("{name} -> {to}: {e}"));
            let parsed = parsers
                .parse(*to, &plan.output)
                .unwrap_or_else(|e| panic!("{name} -> {to}: {e}"));
            assert!(
                !parsed.has_errors(),
                "{name} -> {to} produced something {to} cannot parse:\n{}",
                plan.output
            );
            checked += 1;
        }
    }
    // The count stands here so that adding a language without adding a source for
    // it fails here and not quietly testing a fraction of the matrix.
    // One source per readable language, against every writable target but itself.
    let expected: usize = transpile::READABLE
        .iter()
        .map(|from| transpile::WRITABLE.iter().filter(|to| *to != from).count())
        .sum();
    assert_eq!(
        checked, expected,
        "every ordered pair should have been exercised"
    );
}

#[test]
fn the_real_sample_files_translate_into_something_that_parses() {
    // Toy inputs prove very little.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/sample");
    let sources = [
        "src/ingest.rs",
        "src/main.rs",
        "src/convert.rs",
        "scripts/report.py",
        "cmd/collector.go",
        "cmd/sink.go",
        "web/dashboard.ts",
    ];

    let mut checked = 0;
    for name in sources {
        let path = root.join(name);
        let from = fun_refactor::lang::detect(&path).expect("a known language");
        for to in transpile::WRITABLE {
            if *to == from {
                continue;
            }
            // `plan` verifies its own output; an unparseable result is an error here.
            match transpile::plan(&path, *to) {
                Ok(plan) => {
                    assert!(!plan.output.is_empty(), "{name} -> {to} produced nothing");
                    checked += 1;
                }
                Err(e) => {
                    let message = e.to_string();
                    // The only acceptable refusal is a destination that already
                    // exists, which the sample has for some pairs.
                    assert!(
                        message.contains("already exists"),
                        "{name} -> {to}: {message}"
                    );
                }
            }
        }
    }
    assert!(
        checked >= 15,
        "expected most pairs to translate, got {checked}"
    );
}

#[test]
fn translating_into_a_language_with_no_writer_is_refused() {
    let (_tmp, root) = common::tree(&[("a.rs", RUST_SOURCE)]);
    let error = transpile::plan(&root.join("a.rs"), Language::Yaml).expect_err("no writer");
    assert!(
        error.to_string().contains("no writer"),
        "the refusal should say what is missing: {error}"
    );
}

/// A class with a method, in each source language, spelled that language's way.
const METHODS: &[(&str, &str)] = &[
    (
        "m.ts",
        "export class Repo {\n  name: string;\n\n  label(prefix: string): string {\n    \
         return this.name;\n  }\n}\n",
    ),
    (
        "m.py",
        "class Repo:\n    name: str\n\n    def label(self, prefix: str) -> str:\n        \
         return self.name\n",
    ),
    (
        "m.rs",
        "pub struct Repo {\n    pub name: String,\n}\n\nimpl Repo {\n    \
         pub fn label(&self, prefix: String) -> String {\n        return self.name;\n    }\n}\n",
    ),
    (
        "m.go",
        "package main\n\ntype Repo struct {\n\tName string\n}\n\n\
         func (r *Repo) Label(prefix string) string {\n\treturn r.Name\n}\n",
    ),
    (
        "m.zig",
        "pub const Repo = struct {\n    name: []const u8,\n\n    \
         pub fn label(self: Repo, prefix: []const u8) []const u8 {\n        \
         return self.name;\n    }\n};\n",
    ),
];

#[test]
fn the_receiver_is_spelled_the_way_the_target_spells_it() {
    // Six languages, and the parameter list holds no receiver to rename with the rest.
    for (name, source) in METHODS {
        let from = fun_refactor::lang::detect(std::path::Path::new(name)).unwrap();
        for to in transpile::WRITABLE {
            if *to == from {
                continue;
            }
            let (output, _) = translate(&[(name, source)], name, *to);
            // Bash has no records: the declaration carries loudly instead of a
            // receiver appearing at all.
            if *to == Language::Bash {
                assert!(
                    output.contains(transpile::MARKER),
                    "{name} -> {to} must carry the record it cannot declare:\n{output}"
                );
                continue;
            }
            // Go capitalises an exported field, so the search has to be about the
            // word instead of its spelling.
            let body = output
                .lines()
                .find(|l| l.contains("return") && l.to_lowercase().contains("name"))
                .unwrap_or_else(|| panic!("{name} -> {to} lost the body:\n{output}"));
            let expected = match to {
                Language::Java | Language::TypeScript | Language::Tsx => "this.",
                _ => "self.",
            };
            assert!(
                body.contains(expected),
                "{name} -> {to} should reach the field through `{expected}`, not:\n{body}"
            );
            // And whatever the body reaches through, the signature has to bind.
            let bound = expected.trim_end_matches('.');
            assert!(
                *to == Language::Java
                    || *to == Language::TypeScript
                    || *to == Language::Tsx
                    || output.contains(bound),
                "{name} -> {to} uses `{bound}` without binding it:\n{output}"
            );
        }
    }
}

#[test]
fn a_typescript_class_member_is_public_unless_it_says_otherwise() {
    // The opposite of what a free function does.
    let source = "export class Guard {\n  private secret: string;\n  token: string;\n\n  \
                  check(t: string): boolean {\n    return t === this.secret;\n  }\n\n  \
                  private hash(t: string): string {\n    return t;\n  }\n}\n";
    let (output, _) = translate(&[("g.ts", source)], "g.ts", Language::Java);
    assert!(
        output.contains("private String secret;"),
        "a private field should stay private:\n{output}"
    );
    assert!(
        output.contains("public String token;"),
        "a plain field is public:\n{output}"
    );
    assert!(
        output.contains("public boolean check("),
        "a plain method is public:\n{output}"
    );
    assert!(
        output.contains("private String hash("),
        "a private method should stay private:\n{output}"
    );
}

#[test]
fn zig_says_var_only_where_something_writes() {
    // Zig rejects a `var` nothing writes to.
    let source = "def tally(xs: list[int]) -> int:\n    total = 0\n    label = \"n\"\n    \
                  for x in xs:\n        total = total + x\n    return total\n";
    let (output, _) = translate(&[("t.py", source)], "t.py", Language::Zig);
    assert!(
        output.contains("var total"),
        "the loop writes to `total`:\n{output}"
    );
    assert!(
        output.contains("const label"),
        "`label` is never written to:\n{output}"
    );
}

#[test]
fn zig_carries_what_it_cannot_say_above_the_statement() {
    // Zig is the only target here with no block comment: `//` runs to the end of the line.
    let source = "def greet(name: str) -> str:\n    line = f\"hi {name}\"\n    return line\n";
    let (output, fidelity) = translate(&[("g.py", source)], "g.py", Language::Zig);
    // The f-string crosses whole now, through the formatting helper.
    assert_eq!(fidelity.carried_verbatim, 0, "{output}");
    assert!(
        output.contains("frFormat(\"hi {s}\", .{ name })"),
        "the format crosses as the helper call:\n{output}"
    );
}

#[test]
fn a_word_zig_reserves_is_still_the_name_the_source_wrote() {
    // Go's `error` is Zig's keyword for an error set, and a signature returning one did not
    // parse.
    let source = "package main\n\nfunc Check(a int) error {\n\treturn nil\n}\n";
    let (output, _) = translate(&[("c.go", source)], "c.go", Language::Zig);
    assert!(
        output.contains("@\"error\""),
        "a reserved word carried across is escaped, not renamed:\n{output}"
    );
}

#[test]
fn a_string_keeps_its_escapes_and_does_not_gain_any() {
    // The IR holds what the string *is*, not how the source spelled it.
    let source = "pub const A: &str = \"one\\ntwo\\tthree\";\n\
                  pub const B: &str = \"quote \\\" and back \\\\ slash\";\n";
    for (target, first, second) in [
        (
            Language::Python,
            "A: str = \"one\\ntwo\\tthree\"",
            "B: str = \"quote \\\" and back \\\\ slash\"",
        ),
        (
            Language::Go,
            "const A = \"one\\ntwo\\tthree\"",
            "const B = \"quote \\\" and back \\\\ slash\"",
        ),
        (
            Language::TypeScript,
            "const A: string = \"one\\ntwo\\tthree\"",
            "const B: string = \"quote \\\" and back \\\\ slash\"",
        ),
    ] {
        let (output, _) = translate(&[("s.rs", source)], "s.rs", target);
        assert!(output.contains(first), "{target}:\n{output}");
        assert!(output.contains(second), "{target}:\n{output}");
    }
}

#[test]
fn a_raw_string_keeps_its_backslashes() {
    // `r"\d+"` is a regex, and reading its escapes would turn it into something that
    // matches a different set of strings.
    let source = "pub const PATTERN: &str = r\"\\d+\\.\\d+\";\n";
    let (output, _) = translate(&[("s.rs", source)], "s.rs", Language::Python);
    assert!(
        output.contains("\"\\\\d+\\\\.\\\\d+\""),
        "the backslashes are the value:\n{output}"
    );
}

#[test]
fn a_comment_between_two_parameters_is_not_a_third() {
    // A comment is an *extra* in every one of these grammars, so it can appear between any two
    // nodes anywhere.
    let source =
        "pub fn f(\n    a: i64,\n    // Why b is what it is.\n    b: i64,\n) -> i64 {\n    \
                  return a;\n}\n";
    for target in [Language::Python, Language::TypeScript, Language::Go] {
        let (output, _) = translate(&[("c.rs", source)], "c.rs", target);
        let signature = output
            .lines()
            .find(|l| l.contains("f(") || l.contains("F("))
            .unwrap_or_else(|| panic!("{target}:\n{output}"));
        assert!(
            !signature.contains("Why b is"),
            "{target} read the comment as a parameter:\n{signature}"
        );
        // Two parameters, not three: the count is the point.
        let parameters = signature
            .split_once('(')
            .and_then(|(_, rest)| rest.rsplit_once(')'))
            .map(|(inside, _)| inside.split(',').filter(|p| !p.trim().is_empty()).count())
            .unwrap_or_else(|| panic!("{target}: no parameter list in {signature}"));
        assert_eq!(parameters, 2, "{target}: {signature}");
    }
}

#[test]
fn a_method_is_written_with_its_type() {
    // Rust and Go declare methods apart from their type and the others declare them inside it.
    let source = "pub struct Repo {\n    pub name: String,\n}\n\n\
                  impl Repo {\n    pub fn label(&self) -> String {\n        \
                  return self.name;\n    }\n\n    \
                  pub fn empty() -> Repo {\n        return 0;\n    }\n}\n";
    for (target, method, associated) in [
        (
            Language::Python,
            "    def label(self) -> str:",
            "    @staticmethod",
        ),
        (
            Language::TypeScript,
            "    label(): string {",
            "    static empty(): Repo {",
        ),
        (
            Language::Java,
            "    public String label() {",
            "    public static Repo empty() {",
        ),
        (
            Language::Zig,
            "    pub fn label(self: Repo) []const u8 {",
            "    pub fn empty() Repo {",
        ),
    ] {
        let (output, _) = translate(&[("r.rs", source)], "r.rs", target);
        assert!(output.contains(method), "{target}:\n{output}");
        assert!(output.contains(associated), "{target}:\n{output}");
    }
}

#[test]
fn a_rust_number_leaves_its_width_behind() {
    // `0usize` writes the type into the literal, which is a spelling only Rust has.
    let source = "pub fn f() -> i64 {\n    let n = 0usize;\n    return 1i32;\n}\n";
    for target in transpile::WRITABLE {
        if *target == Language::Rust {
            continue;
        }
        let (output, fidelity) = translate(&[("n.rs", source)], "n.rs", *target);
        assert!(
            !output.contains("0usize") && !output.contains("1i32"),
            "{target} carried Rust's suffix. {} statement(s) went over verbatim{}:\n{output}",
            fidelity.carried_verbatim,
            match fidelity.notes.is_empty() {
                true => String::new(),
                false => format!(" ({})", fidelity.notes.join("; ")),
            }
        );
    }
}

#[test]
fn a_doc_comment_cannot_end_itself_early() {
    // `*/` closes a block comment, and a doc comment quoting a glob carries that sequence in
    // the middle of a sentence.
    let source = "/// Both routers: `app/**/route.ts` under an `api` segment.\n\
                  pub fn routes() -> i64 {\n    return 1;\n}\n";
    for target in [Language::Java, Language::TypeScript] {
        let (output, _) = translate(&[("d.rs", source)], "d.rs", target);
        assert!(
            !output.contains("`app/**/route.ts`"),
            "{target} left a comment terminator inside a comment:\n{output}"
        );
    }
}

#[test]
fn a_discard_is_not_a_binding() {
    // `let _ = f();` binds nothing: it is a call whose result is deliberately dropped.
    let source = "pub fn f() {\n    let _ = println(1);\n}\n";
    for target in [Language::Python, Language::TypeScript, Language::Go] {
        let (output, _) = translate(&[("u.rs", source)], "u.rs", target);
        assert!(
            !output.contains("  = ") && !output.contains(" := "),
            "{target} declared something with no name:\n{output}"
        );
    }
}

#[test]
fn a_tuple_struct_is_refused_rather_than_emptied() {
    // A record in the IR is a *named* product, and a tuple struct's field has no name.
    let source = "pub struct Wrapper(Vec<String>);\n";
    let (output, fidelity) = translate(&[("w.rs", source)], "w.rs", Language::Python);
    assert_eq!(fidelity.records, 0, "{output}");
    assert!(
        output.contains("pub struct Wrapper(Vec<String>);"),
        "the source has to be in the output:\n{output}"
    );
}

/// The same conditional expression, written five ways.
const TERNARY: &[(&str, &str)] = &[
    (
        "t.py",
        "def pick(a: int) -> int:\n    return 1 if a > 0 else 2\n",
    ),
    (
        "t.ts",
        "export function pick(a: number): number {\n  return a > 0 ? 1 : 2;\n}\n",
    ),
    (
        "t.rs",
        "pub fn pick(a: i64) -> i64 {\n    return if a > 0 { 1 } else { 2 };\n}\n",
    ),
    (
        "T.java",
        "public class T {\n    public int pick(int a) {\n        return a > 0 ? 1 : 2;\n    }\n}\n",
    ),
    (
        "t.zig",
        "pub fn pick(a: i64) i64 {\n    return if (a > 0) 1 else 2;\n}\n",
    ),
];

#[test]
fn a_conditional_expression_crosses_between_the_five_that_have_one() {
    // One expression that chooses between two.
    for (name, source) in TERNARY {
        // TypeScript's `number` is a float.
        let rust_expected = match *name {
            "t.ts" => "if a > 0.0 { 1 } else { 2 }",
            _ => "if a > 0 { 1 } else { 2 }",
        };
        for (target, expected) in [
            (Language::Python, "1 if a > 0 else 2"),
            (Language::TypeScript, "a > 0 ? 1 : 2"),
            (Language::Rust, rust_expected),
            (Language::Java, "a > 0 ? 1 : 2"),
            (Language::Zig, "if (a > 0) 1 else 2"),
        ] {
            if fun_refactor::lang::detect(std::path::Path::new(name)) == Some(target) {
                continue;
            }
            let (output, _) = translate(&[(name, source)], name, target);
            assert!(
                output.contains(expected),
                "{name} -> {target} should say `{expected}`:\n{output}"
            );
        }
        // Go has no ternary, and this one is the whole of a return, an `if`/`else` said
        // shorter, so Go writes the `if`/`else`.
        let (output, fidelity) = translate(&[(name, source)], name, Language::Go);
        assert!(
            output.contains("if a > 0 {"),
            "{name} -> go returns from each branch.\n{output}"
        );
        assert!(
            output.contains("return 1") && output.contains("return 2"),
            "{name} -> go returns from each branch.\n{output}"
        );
        assert_eq!(
            fidelity.carried_verbatim, 0,
            "a lowered ternary is not a loss:\n{output}"
        );
    }
}

#[test]
fn a_base_class_is_carried_where_it_can_be_and_reported_where_it_cannot() {
    // Three of these languages have inheritance and the rest do not.
    let source = "export class Primitive extends Element {\n  value: string;\n\n  \
                  read(): string {\n    return this.value;\n  }\n}\n";
    for (target, expected) in [
        (Language::Java, "class Primitive extends Element {"),
        (Language::Python, "class Primitive(Element):"),
    ] {
        let (output, _) = translate(&[("p.ts", source)], "p.ts", target);
        assert!(output.contains(expected), "{target}:\n{output}");
    }
    for target in [Language::Rust, Language::Go, Language::Zig] {
        let (output, fidelity) = translate(&[("p.ts", source)], "p.ts", target);
        assert!(
            fidelity
                .notes
                .iter()
                .any(|note| note.contains("extends `Element`")),
            "{target} dropped the base without a word:\n{output}\n{:?}",
            fidelity.notes
        );
    }
}

#[test]
fn zig_pointers_and_optionals_are_read_as_what_they_are() {
    // The grammar calls `?T` a `nullable_type`, against every expectation the spelling sets.
    let source = "pub const Store = struct {\n    n: i64,\n};\n\n\
                  pub fn find(store: *Store, key: ?[]const u8) ?i64 {\n    return 1;\n}\n";
    let (output, fidelity) = translate(&[("p.zig", source)], "p.zig", Language::TypeScript);
    assert!(
        output.contains("find(store: Store, key: string | null): number | null"),
        "{output}"
    );
    // And the pointer is not a type this tool does not know.
    assert_eq!(fidelity.signatures_with_foreign_types, 0, "{output}");
}

#[test]
fn a_zig_comptime_parameter_is_refused_rather_than_read_as_a_value() {
    // `comptime T: type` is Zig's generics: the parameter is a *type*, supplied where another
    // language writes `<T>`.
    let source = "fn Lazy(comptime T: type, comptime C: type) type {\n    return T;\n}\n";
    let (output, fidelity) = translate(&[("l.zig", source)], "l.zig", Language::Go);
    assert_eq!(fidelity.functions, 0, "{output}");
    assert!(
        output.contains("comptime T: type"),
        "carried whole:\n{output}"
    );
}

#[test]
fn a_zig_destructuring_binds_every_name() {
    // `const a, const b = pair;` binds two names.
    let source = "fn f(pair: T) void {\n    const a, const b = pair;\n    _ = a;\n    _ = b;\n}\n";
    let (output, fidelity) = translate(&[("d.zig", source)], "d.zig", Language::TypeScript);
    assert_eq!(fidelity.carried_verbatim, 0, "{output}");
    assert!(
        output.contains("[a, b] = frTup;")
            && output.contains("let a;")
            && output.contains("let b;"),
        "both names bind and outlive the block:\n{output}"
    );
}

#[test]
fn an_underscore_is_not_a_name_to_re_case() {
    // `_` is the word for "no name" in four of these languages.
    let source = "fn f(_: *Analyser, value: i64) void {\n    _ = value;\n}\n";
    for target in [Language::Go, Language::Java, Language::TypeScript] {
        let (output, _) = translate(&[("u.zig", source)], "u.zig", target);
        assert!(
            !output.contains(" = value") || output.contains("_ = value"),
            "{target} lost the discard's name:\n{output}"
        );
    }
}

#[test]
fn a_note_is_reported_even_when_nothing_was_carried() {
    // Not every note is about a carried construct.
    let source = "export class Primitive extends Element {\n  value: string;\n}\n";
    let (_, fidelity) = translate(&[("n.ts", source)], "n.ts", Language::Rust);
    assert_eq!(fidelity.carried_verbatim, 0);
    assert!(!fidelity.notes.is_empty(), "{:?}", fidelity.notes);
}

#[test]
fn a_decorated_method_is_still_a_method() {
    // `@staticmethod` describes the shape of the binding, not its behaviour.
    let source =
        "class A:\n    @staticmethod\n    def make(x: int) -> int:\n        return x\n\n    \
                  def use(self) -> int:\n        return 1\n";
    let (output, fidelity) = translate(&[("a.py", source)], "a.py", Language::TypeScript);
    assert!(
        output.contains("static make(x: number): number {"),
        "{output}"
    );
    assert!(output.contains("use(): number {"), "{output}");
    assert_eq!(fidelity.functions, 2, "{output}");
}

#[test]
fn a_decorator_that_changes_behaviour_is_not_read_as_a_plain_method() {
    // A route, a cache, a retry: reading one as an ordinary method would drop the part
    // that mattered and say nothing.
    let source =
        "class A:\n    @app.route(\"/x\")\n    def handler(self) -> int:\n        return 1\n";
    let (output, fidelity) = translate(&[("b.py", source)], "b.py", Language::TypeScript);
    assert!(fidelity.carried_verbatim > 0, "{output}");
    assert!(output.contains("@app.route"), "carried whole:\n{output}");
}

#[test]
fn a_class_member_that_is_not_understood_is_not_a_member_that_is_not_there() {
    // Every reader ended its member loop with `_ => {}`.
    let source = "public class A {\n    static { System.loadLibrary(\"x\"); }\n    \
                  public int get() { return 1; }\n}\n";
    let (output, fidelity) = translate(&[("A.java", source)], "A.java", Language::Python);
    assert!(fidelity.carried_verbatim > 0, "{output}");
    assert!(
        output.contains("System.loadLibrary"),
        "the initialiser has to be in the output:\n{output}"
    );
}

#[test]
fn a_rust_raw_identifier_is_the_name_without_the_escape() {
    // `r#where` *is* the identifier `where`: the prefix is how Rust spells a name that collides
    // with a keyword.
    let source = "pub fn r#where(r#type: i64) -> i64 {\n    return r#type;\n}\n";
    let (output, _) = translate(&[("w.rs", source)], "w.rs", Language::TypeScript);
    assert!(output.contains("function where(type: number)"), "{output}");
}

#[test]
fn a_module_level_parameter_called_self_is_still_a_parameter() {
    // Python's `self` is a convention inside a class and an ordinary name outside one.
    let source = "def deinit(self: Store, uri: str) -> None:\n    return None\n";
    let (output, _) = translate(&[("s.py", source)], "s.py", Language::TypeScript);
    assert!(
        output.contains("function deinit(self: Store, uri: string)"),
        "{output}"
    );
}

#[test]
fn a_constructor_is_spelled_the_way_each_target_spells_one() {
    // Three of these languages have a constructor and three have a habit.
    let source = "public class Store {\n    int n;\n    public Store(int n) { this.n = n; }\n}\n";
    for (target, expected) in [
        (Language::Python, "def __init__(self, n: int):"),
        (Language::TypeScript, "constructor(n: number) {"),
        (Language::Rust, "pub fn new(n: i64) -> Self {"),
        (Language::Go, "func NewStore(n int) Store {"),
        (Language::Zig, "pub fn init(n: i64) Store {"),
    ] {
        let (output, _) = translate(&[("Store.java", source)], "Store.java", target);
        assert!(output.contains(expected), "{target}:\n{output}");
    }
}

#[test]
fn a_constructor_body_that_assigns_through_a_receiver_builds_the_value() {
    // Rust, Go and Zig build a value and return it.
    let source = "public class Store {\n    int n;\n    public Store(int n) { this.n = n; }\n}\n";
    for (target, expected) in [
        (Language::Rust, "Store { n: n }"),
        (Language::Go, "return Store{n: n}"),
        (Language::Zig, "return Store{ .n = n }"),
    ] {
        let (output, _) = translate(&[("Store.java", source)], "Store.java", target);
        assert!(output.contains(expected), "{target}:\n{output}");
        assert!(!output.contains("self.n = n"), "{target}:\n{output}");
    }
}

#[test]
fn only_a_function_that_returns_the_type_is_read_as_making_one() {
    // Rust, Go and Zig have no constructor, only a habit, and the habit is a constructor only
    // when it also returns the thing.
    let source = "pub struct Store {\n    pub n: i64,\n}\n\n\
                  impl Store {\n    pub fn new(n: i64) -> Store {\n        return 0;\n    }\n\n    \
                  pub fn new_count(n: i64) -> i64 {\n        return n;\n    }\n}\n";
    let (output, _) = translate(&[("s.rs", source)], "s.rs", Language::Python);
    assert!(output.contains("def __init__(self, n: int):"), "{output}");
    assert!(output.contains("def new_count(n: int) -> int:"), "{output}");
}

#[test]
fn a_generic_impl_still_belongs_to_its_type() {
    // `impl<'a> Ctx<'a>` is an impl on `Ctx`.
    let source = "pub struct Ctx<'a> {\n    pub name: &'a str,\n}\n\n\
                  impl<'a> Ctx<'a> {\n    pub fn label(&self) -> String {\n        \
                  return self.name;\n    }\n}\n";
    let (output, _) = translate(&[("c.rs", source)], "c.rs", Language::Python);
    assert!(
        output.contains("class Ctx:") && output.contains("    def label(self) -> str:"),
        "the method belongs inside the class:\n{output}"
    );
}

#[test]
fn a_container_passed_by_reference_is_still_a_container() {
    // The reference has to come off *first*.
    let source =
        "pub fn f(by_name: &HashMap<String, Vec<i64>>, xs: &[i64], s: &'a str) -> i64 {\n    \
                  return 1;\n}\n";
    let (output, _) = translate(&[("m.rs", source)], "m.rs", Language::Python);
    assert!(
        output.contains("def f(by_name: dict[str, list[int]], xs: list[int], s: str) -> int:"),
        "{output}"
    );
}

#[test]
fn a_lifetime_is_not_a_type_argument() {
    // `Node<'_>` is a `Node`.
    let source = "pub fn f(n: Node<'_>) -> i64 {\n    return 1;\n}\n";
    let (output, _) = translate(&[("n.rs", source)], "n.rs", Language::TypeScript);
    assert!(output.contains("function f(n: Node): number"), "{output}");
}

#[test]
fn a_nested_container_keeps_every_layer() {
    // The entry point and the recursion have to be the same function.
    let source = "package main\n\nfunc F(byName map[string][]int) int {\n\treturn 1\n}\n";
    let (output, _) = translate(&[("g.go", source)], "g.go", Language::Python);
    assert!(
        output.contains("def f(by_name: dict[str, list[int]]) -> int:"),
        "{output}"
    );
}

#[test]
fn a_zig_optional_of_a_qualified_type_is_still_optional() {
    // The grammar binds `?` tighter than `.`, so `?http.Request` arrives as a field expression
    // whose left side is a nullable `http`, inside out.
    let source = "pub fn f(r: ?http.Request) void {\n    return;\n}\n";
    let (output, _) = translate(&[("q.zig", source)], "q.zig", Language::TypeScript);
    assert!(
        output.contains("function f(r: http.Request | null): void"),
        "{output}"
    );
}

#[test]
fn a_zig_map_comes_home_a_map() {
    // A generic type in Zig is a name *applied* to its arguments, which the writer emits.
    let source = "pub fn f(units: std.StringHashMap([]const u8), n: std.AutoHashMap(i64, bool)) void {\n    \
                  return;\n}\n";
    let (output, _) = translate(&[("h.zig", source)], "h.zig", Language::Python);
    assert!(
        output.contains("def f(units: dict[str, str], n: dict[int, bool]) -> None:"),
        "{output}"
    );
}

#[test]
fn a_readonly_array_is_an_array() {
    // `readonly string[]` is a `string[]` that says you may not write to it, and no
    // other language here has anywhere to put that.
    let source = "export function f(xs: readonly string[]): number {\n  return 1;\n}\n";
    let (output, _) = translate(&[("r.ts", source)], "r.ts", Language::Python);
    // TypeScript has one numeric type, so `number` crosses as a float.
    assert!(
        output.contains("def f(xs: list[str]) -> float:"),
        "{output}"
    );
}

#[test]
fn a_python_module_binding_is_a_constant_whatever_it_is_called() {
    // Python has no `const`, so a module-level binding is the only thing a constant can look
    // like.
    let source = "actions = [1, 2]\nMAX = 3\n";
    let (output, fidelity) = translate(&[("c.py", source)], "c.py", Language::TypeScript);
    assert_eq!(fidelity.constants, 2, "{output}");
    assert!(output.contains("const actions"), "{output}");
    assert!(output.contains("const MAX"), "{output}");
}

#[test]
fn a_coalesce_crosses_as_the_question_it_asks() {
    // `a ??
    let source = "export function f(x: number | null): number {\n  const a = x ?? 5;\n  \
                  return a;\n}\n";
    for (target, expected) in [
        (Language::Python, "a = x if x is not None else 5"),
        (Language::Rust, "let a = x.unwrap_or(5);"),
        (Language::Zig, "const a = x orelse 5;"),
        (Language::Java, "var a = Objects.requireNonNullElse(x, 5);"),
    ] {
        let (output, _) = translate(&[("c.ts", source)], "c.ts", target);
        assert!(output.contains(expected), "{target}:\n{output}");
    }
    let (output, fidelity) = translate(&[("c.ts", source)], "c.ts", Language::Go);
    assert!(
        output.contains(
            "func() any { frOpt1 := any(x); if frOpt1 != nil { return frOpt1 }; return 5 }()"
        ),
        "{output}"
    );
    assert_eq!(fidelity.carried_verbatim, 0, "{output}");
}

#[test]
fn a_value_that_cannot_be_named_twice_is_not_named_twice() {
    // Python and Java can only ask "is this absent" by naming the value.
    let source = "export function f(): number {\n  const a = get(\"x\") ?? 5;\n  return a;\n}\n";
    let (output, fidelity) = translate(&[("d.ts", source)], "d.ts", Language::Python);
    assert_eq!(fidelity.carried_verbatim, 0, "python:\n{output}");
    assert!(
        output.contains("fr_opt_1 if (fr_opt_1 := get(\"x\")) is not None else 5"),
        "the walrus names the value once:\n{output}"
    );
    let (output, fidelity) = translate(&[("d.ts", source)], "d.ts", Language::Java);
    assert_eq!(fidelity.carried_verbatim, 0, "java:\n{output}");
    assert!(
        output.contains("java.util.Optional.ofNullable(get(\"x\")).orElse(5)"),
        "Optional names the value once:\n{output}"
    );
    let (output, _) = translate(&[("d.ts", source)], "d.ts", Language::Zig);
    assert!(output.contains("get(\"x\") orelse 5"), "{output}");
}

#[test]
fn a_shorthand_property_is_a_property() {
    // `{ species }` means `{ species: species }`, the shorthand every modern TypeScript file
    // uses.
    let source = "export function f(species: string, take: number): object {\n  \
                  return { species, take };\n}\n";
    let (output, fidelity) = translate(&[("o.ts", source)], "o.ts", Language::Python);
    assert!(
        output.contains("return {\"species\": species, \"take\": take}"),
        "{output}"
    );
    assert_eq!(fidelity.carried_verbatim, 0, "{output}");
}

#[test]
fn an_error_read_inside_a_collection_still_crosses() {
    let source = "package main\n\nfunc load(path string) []string {\n\t\
                  data, err := read(path)\n\tif err != nil {\n\t\t\
                  return []string{err.Error()}\n\t}\n\treturn data\n}\n";
    let tmp = tempfile::tempdir().expect("a temporary directory");
    let go = tmp.path().join("load.go");
    std::fs::write(&go, source).expect("the fixture");
    let out = tmp.path().join("load.py");
    let plan = fun_refactor::transpile::plan_to(&go, Language::Python, Some(&out), true)
        .expect("go translates into python");
    assert!(
        plan.output.contains("[str(err)]"),
        "the error read never crossed: {}",
        plan.output
    );
    assert!(
        !plan.output.contains(".Error()"),
        "Python has no `.Error()`: {}",
        plan.output
    );
}
