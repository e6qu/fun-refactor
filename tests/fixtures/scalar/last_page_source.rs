use super::source_connection::{
    lean, must_succeed, proof_input, retain, rust_sample, write_receipt, SourceProof, Toolchains,
    RECEIPT_FILE, RUST_FILE,
};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

const SOURCE: &[u8] = include_bytes!("last-page-index.rs");
const SPEC: &str = include_str!("last-page-index-spec.lean");
const PROOF_BODY: &str = include_str!("last-page-index-proof.lean");
const SPEC_FILE: &str = "last-page-index-spec.lean";
const LEAN_FILE: &str = "LastPageIndexSource.lean";
const PATCH_FILE: &str = "last-page-index.patch";
const FILES: &[&str] = &[RUST_FILE, SPEC_FILE, LEAN_FILE, RECEIPT_FILE];
const CASES: &[(i64, i64)] = &[
    (0, 10),
    (-1, 10),
    (21, 0),
    (21, -5),
    (1, 10),
    (20, 10),
    (21, 10),
    (i64::MAX, 1),
    (i64::MAX, i64::MAX),
    (i64::MIN, 1),
];
const PROOF: SourceProof = SourceProof {
    module: LEAN_FILE,
    claim: "RustPageSource.lastPageSourceBehavior",
    schema: "fr-rust-last-page-source-proof-1",
    render: proof_module,
};

fn proof_module(source: &[u8]) -> String {
    format!("{}\n{SPEC}\n{PROOF_BODY}", proof_input(source))
}

fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    must_succeed(
        Command::new("git")
            .current_dir(root)
            .args(["-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .unwrap(),
    )
    .stdout
}

fn delivery_current(root: &Path, receipt: &Value, tools: &Toolchains) -> bool {
    fs::read(root.join(SPEC_FILE)).is_ok_and(|bytes| bytes == SPEC.as_bytes())
        && PROOF.current(root, receipt, tools)
}

#[test]
fn new_last_page_source_and_spec_replay_from_a_delivered_patch() {
    let tools = Toolchains::current();
    let author = tempfile::tempdir().unwrap();
    let root = author.path();
    fs::write(root.join(RUST_FILE), SOURCE).unwrap();
    fs::write(root.join(SPEC_FILE), SPEC).unwrap();
    let receipt = PROOF.checked(root, &tools);
    rust_sample(
        root,
        "last_page_index",
        CASES,
        b"-1\n-1\n-1\n-1\n0\n1\n2\n9223372036854775806\n0\n-1\n",
    );
    write_receipt(root, &receipt);
    assert!(delivery_current(root, &receipt, &tools));

    git(root, &["init", "--quiet"]);
    let mut add = vec!["add", "--intent-to-add", "--"];
    add.extend_from_slice(FILES);
    git(root, &add);
    let mut diff = vec!["diff", "--binary", "--"];
    diff.extend_from_slice(FILES);
    let patch = root.join(PATCH_FILE);
    fs::write(&patch, git(root, &diff)).unwrap();

    let receiver = tempfile::tempdir().unwrap();
    let dest = receiver.path();
    git(dest, &["init", "--quiet"]);
    git(dest, &["apply", "--check", patch.to_str().unwrap()]);
    git(dest, &["apply", patch.to_str().unwrap()]);
    for file in FILES {
        assert_eq!(
            fs::read(root.join(file)).unwrap(),
            fs::read(dest.join(file)).unwrap(),
            "{file}"
        );
    }
    let delivered: Value =
        serde_json::from_slice(&fs::read(dest.join(RECEIPT_FILE)).unwrap()).unwrap();
    assert_eq!(delivered, receipt);
    assert!(delivery_current(dest, &delivered, &tools));
    assert_eq!(PROOF.checked(dest, &tools), delivered);
    rust_sample(
        dest,
        "last_page_index",
        CASES,
        b"-1\n-1\n-1\n-1\n0\n1\n2\n9223372036854775806\n0\n-1\n",
    );

    fs::write(dest.join(SPEC_FILE), format!("{SPEC}\n")).unwrap();
    assert!(!delivery_current(dest, &delivered, &tools));
    fs::write(dest.join(SPEC_FILE), SPEC).unwrap();
    assert!(delivery_current(dest, &delivered, &tools));
    let mut changed_source = SOURCE.to_vec();
    changed_source.push(b'\n');
    fs::write(dest.join(RUST_FILE), changed_source).unwrap();
    assert!(!delivery_current(dest, &delivered, &tools));

    retain(
        root,
        "last-page-index-source",
        &[RUST_FILE, SPEC_FILE, LEAN_FILE, RECEIPT_FILE, PATCH_FILE],
    );
}

#[test]
fn last_page_spec_rejects_an_off_by_one_in_new_source() {
    let tools = Toolchains::current();
    let source = std::str::from_utf8(SOURCE).unwrap();
    let wrong = source.replace("items - 1", "items - 0");
    assert_ne!(wrong, source);
    let work = tempfile::tempdir().unwrap();
    fs::write(work.path().join(RUST_FILE), wrong.as_bytes()).unwrap();
    rust_sample(
        work.path(),
        "last_page_index",
        CASES,
        b"-1\n-1\n-1\n-1\n0\n2\n2\n9223372036854775807\n1\n-1\n",
    );

    // This is a checked counterexample to the fixed, independent spec.
    // The Rust compiles and the reader evaluates the mutant before we refuse it.
    let counterexample = format!(
        "{}\n{SPEC}\n{}",
        proof_input(wrong.as_bytes()),
        r#"
example : RustPageSource.runSource RustPageSource.sourceBytes 20 10 = some (.int 2) ∧
    ¬ RustPageSource.LastPageIndexSpec 20 10 2 := by
  constructor
  · rfl
  · unfold RustPageSource.LastPageIndexSpec
    decide
"#
    );
    must_succeed(lean(work.path(), "WrongLastPage.lean", &counterexample));
    let error = PROOF.check(work.path(), &tools).unwrap_err();
    assert!(
        error.contains("rfl") && error.contains("lastPageTerm"),
        "{error}"
    );
    assert!(!work.path().join(RECEIPT_FILE).exists());
}
