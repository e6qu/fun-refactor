use fun_refactor::{formal_kernel, spec};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const SOURCE: &[u8] = include_bytes!("../../agent-eval/proof-writing/fixtures/src/pages.rs");
const CHECKER: &str = include_str!("source-connection.lean");
const TACTICS: &str = include_str!("page-count.tactics");
const LEAN_FILE: &str = "PageCountSource.lean";
const RUST_FILE: &str = "subject.rs";

const CLAIM: &str = r#"
namespace RustPageSource

theorem pageArithmetic (items size : Int)
    (_h_items : -9223372036854775808 ≤ items ∧ items ≤ 9223372036854775807)
    (_h_size : -9223372036854775808 ≤ size ∧ size ≤ 9223372036854775807) :
    FrRustScalar.eval true 6 [.int items, .int size] pageModelTerm =
      some (.int (pageModel items size)) := by
"#;

const SOURCE_CLAIM: &str = r#"
theorem sourceTerm : parseSource sourceBytes = some pageModelTerm := by rfl

theorem sourceBehavior (items size : Int)
    (hi : -9223372036854775808 ≤ items ∧ items ≤ 9223372036854775807)
    (hs : -9223372036854775808 ≤ size ∧ size ≤ 9223372036854775807) :
    runSource sourceBytes items size = some (.int (pageModel items size)) := by
  unfold runSource
  rw [sourceTerm]
  exact pageArithmetic items size hi hs

#print axioms sourceBehavior

end RustPageSource
"#;

fn transcript(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn must_succeed(output: Output) -> Output {
    assert!(output.status.success(), "{}", transcript(&output));
    output
}

fn version(program: &str) -> String {
    let output = must_succeed(Command::new(program).arg("--version").output().unwrap());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

struct Toolchains {
    lean: String,
    rustc: String,
}

impl Toolchains {
    fn current() -> Self {
        let lean = version("lean");
        let pinned = spec::LEAN_TOOLCHAIN.rsplit_once(":v").unwrap().1;
        assert!(lean.contains(&format!("version {pinned},")), "{lean}");
        Self {
            lean,
            rustc: version("rustc"),
        }
    }
}

fn proof_input(source: &[u8]) -> String {
    // Decimal numerals carry the bytes to Lean without Rust string interpretation
    // or interpolation of any Rust identifier, syntax or extracted term.
    let bytes = source
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{}\n{CHECKER}\nset_option maxRecDepth 4096\n\
         set_option maxHeartbeats 600000\n\
         def RustPageSource.sourceBytes : List Nat := [{bytes}]\n",
        formal_kernel::LEAN_SOURCE
    )
}

fn proof_module(source: &[u8]) -> String {
    format!(
        "{}\n{CLAIM}{}\n{SOURCE_CLAIM}",
        proof_input(source),
        TACTICS.replace("MODEL", "pageModel")
    )
}

fn lean(root: &Path, module: &str) -> Output {
    fs::write(root.join(LEAN_FILE), module).unwrap();
    Command::new("lean")
        .current_dir(root)
        .args(["-j", "1", "-DwarningAsError=true", LEAN_FILE])
        .output()
        .unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn inputs(source: &[u8], module: &str, tools: &Toolchains) -> Value {
    json!({
        "schema": "fr-rust-page-source-proof-1",
        "claim": "RustPageSource.sourceBehavior",
        "source_sha256": sha256(source),
        "proof_module_sha256": sha256(module.as_bytes()),
        "lean": tools.lean,
        "rustc": tools.rustc,
    })
}

fn check(root: &Path, tools: &Toolchains) -> Result<Value, String> {
    let source = fs::read(root.join(RUST_FILE)).unwrap();
    let module = proof_module(&source);
    let output = lean(root, &module);
    let messages = transcript(&output);
    if !output.status.success() {
        return Err(messages);
    }
    assert!(
        messages.contains("RustPageSource.sourceBehavior"),
        "{messages}"
    );
    assert!(!messages.contains("sorryAx"), "{messages}");
    Ok(inputs(&source, &module, tools))
}

fn checked(root: &Path, tools: &Toolchains) -> Value {
    check(root, tools).unwrap_or_else(|error| {
        let source = fs::read(root.join(RUST_FILE)).unwrap();
        let probe = format!(
            "{}\n#eval RustPageSource.parseSource RustPageSource.sourceBytes\n",
            proof_input(&source)
        );
        fs::write(root.join("ReaderProbe.lean"), probe).unwrap();
        let output = Command::new("lean")
            .current_dir(root)
            .args(["-j", "1", "ReaderProbe.lean"])
            .output()
            .unwrap();
        panic!("{error}\nReader diagnostic:\n{}", transcript(&output));
    })
}

fn current(root: &Path, receipt: &Value, tools: &Toolchains) -> bool {
    let source = fs::read(root.join(RUST_FILE)).unwrap();
    let Ok(module) = fs::read_to_string(root.join(LEAN_FILE)) else {
        return false;
    };
    module == proof_module(&source) && *receipt == inputs(&source, &module, tools)
}

fn rust_sample(root: &Path, symbol: &str, expected: &[u8]) {
    fs::write(
        root.join("runtime.rs"),
        format!(
            "include!(\"{RUST_FILE}\");\n\
             fn main() {{\n\
               for (items, size) in [(21, 10), (20, 10), (-1, 0), (i64::MAX, 1)] {{\n\
                 println!(\"{{}}\", {symbol}(items, size));\n\
               }}\n\
             }}\n"
        ),
    )
    .unwrap();
    for level in ["0", "3"] {
        let executable = root.join(format!("runtime-{level}{}", std::env::consts::EXE_SUFFIX));
        must_succeed(
            Command::new("rustc")
                .current_dir(root)
                .args(["--edition=2024", "-Dwarnings", "-C", "overflow-checks=yes"])
                .args(["-C", &format!("opt-level={level}"), "runtime.rs", "-o"])
                .arg(&executable)
                .output()
                .unwrap(),
        );
        let output = must_succeed(Command::new(executable).output().unwrap());
        assert_eq!(output.stdout.as_slice(), expected, "Rust opt-level {level}");
    }
}

#[test]
fn rust_page_source_proof_replays_and_expires_on_exact_inputs() {
    let tools = Toolchains::current();
    let original = tempfile::tempdir().unwrap();
    fs::write(original.path().join(RUST_FILE), SOURCE).unwrap();
    let receipt = checked(original.path(), &tools);
    rust_sample(
        original.path(),
        "page_count",
        b"3\n2\n-1\n9223372036854775807\n",
    );

    // Replay the delivered bytes in a fresh directory, without the original test tree.
    let replay = tempfile::tempdir().unwrap();
    for file in [RUST_FILE, LEAN_FILE] {
        fs::copy(original.path().join(file), replay.path().join(file)).unwrap();
    }
    assert!(current(replay.path(), &receipt, &tools));
    assert_eq!(checked(replay.path(), &tools), receipt);

    let source = String::from_utf8_lossy(SOURCE);
    // A name and layout change has the same semantics, but it is a new source.
    let renamed = source
        .replace("page_count", "required_pages")
        .replace("items", "records")
        .replace("size", "capacity")
        .replace("quotient", "complete")
        .replace("pub fn", "pub  fn");
    assert_ne!(renamed.as_bytes(), SOURCE);
    fs::write(replay.path().join(RUST_FILE), renamed.as_bytes()).unwrap();
    assert!(!current(replay.path(), &receipt, &tools));
    let renewed = checked(replay.path(), &tools);
    assert!(current(replay.path(), &renewed, &tools));
    assert_ne!(receipt["source_sha256"], renewed["source_sha256"]);
    rust_sample(
        replay.path(),
        "required_pages",
        b"3\n2\n-1\n9223372036854775807\n",
    );

    let mut module = proof_module(renamed.as_bytes());
    module.push_str("\n-- A changed checker artifact also invalidates the receipt.\n");
    fs::write(replay.path().join(LEAN_FILE), module).unwrap();
    assert!(!current(replay.path(), &renewed, &tools));

    if let Some(directory) = std::env::var_os("FR_SCALAR_ARTIFACTS") {
        let output = Path::new(&directory).join("page-count-source");
        fs::create_dir_all(&output).unwrap();
        for file in [RUST_FILE, LEAN_FILE] {
            fs::copy(original.path().join(file), output.join(file)).unwrap();
        }
        let mut bytes = serde_json::to_vec_pretty(&receipt).unwrap();
        bytes.push(b'\n');
        fs::write(output.join("receipt.json"), bytes).unwrap();
    }
}

#[test]
fn rust_page_source_proof_rejects_fresh_wrong_rounding_and_unknown_syntax() {
    let tools = Toolchains::current();
    let source = String::from_utf8_lossy(SOURCE);
    let wrong = source.replace("quotient + 1", "quotient + 0");
    assert_ne!(wrong.as_bytes(), SOURCE);
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join(RUST_FILE), wrong.as_bytes()).unwrap();
    rust_sample(
        root.path(),
        "page_count",
        b"2\n2\n-1\n9223372036854775807\n",
    );

    // The bad Rust compiles and the reader accepts it. The fresh proof fails
    // because of the behavior change, not a stale receipt or a parse refusal.
    let admitted = format!(
        "{}\nexample : RustPageSource.runSource RustPageSource.sourceBytes 21 10 \
         = some (.int 2) := by rfl\n",
        proof_input(wrong.as_bytes())
    );
    must_succeed(lean(root.path(), &admitted));
    let error = check(root.path(), &tools).unwrap_err();
    assert!(
        error.contains("rfl") && error.contains("pageModelTerm"),
        "{error}"
    );

    for unsupported in [
        source.replace("quotient + 1", "quotient.saturating_add(1)"),
        format!("{source}\npub fn extra() {{}}\n"),
    ] {
        assert_ne!(unsupported.as_bytes(), SOURCE);
        fs::write(root.path().join(RUST_FILE), unsupported.as_bytes()).unwrap();
        rust_sample(
            root.path(),
            "page_count",
            b"3\n2\n-1\n9223372036854775807\n",
        );
        let refused = format!(
            "{}\nexample : RustPageSource.parseSource RustPageSource.sourceBytes = none := by rfl\n",
            proof_input(unsupported.as_bytes())
        );
        must_succeed(lean(root.path(), &refused));
    }
}
