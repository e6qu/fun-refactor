use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

const FR: &str = env!("CARGO_BIN_EXE_fr");
const TARGET: &str = "specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity";

fn external(root: &Path, program: &str, args: &[&str]) -> Output {
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{program} {args:?}: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn sdk_report(kind: &str, value: &Value) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("python3")
        .args(["-c", "import json,sys; from fr_ir import ir; value=json.load(sys.stdin); parsed=getattr(ir,sys.argv[1]).from_data(value); assert parsed.to_data()==value", kind])
        .env("PYTHONPATH", Path::new(env!("CARGO_MANIFEST_DIR")).join("sdk/python/src"))
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(value).unwrap())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn proof_discovery_reports_scope_and_refuses_ambiguous_or_unsupported_sources() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("lean-toolchain"),
        fun_refactor::spec::LEAN_TOOLCHAIN,
    )
    .unwrap();
    std::fs::write(root.path().join("lakefile.toml"), "name = \"discovery\"\n").unwrap();
    let path = root.path().join("Example.lean");
    let list = [
        "proof",
        "list",
        "Example.lean",
        "--limit",
        "8",
        "--bytes",
        "8192",
    ];
    for (source, status) in [
        ("def value : Nat := 3\n", "no-theorems"),
        (
            "theorem unchanged : True := by trivial\n",
            "no-marked-regions",
        ),
    ] {
        std::fs::write(&path, source).unwrap();
        let output = run(root.path(), &list);
        assert!(output.status.success(), "{}", report(&output));
        let found = report(&output);
        sdk_report("ProofTargets", &found);
        assert_eq!(found["discovery"]["status"], status);
        assert!(found["catalog"].as_array().unwrap().is_empty());
    }
    let source = ["Left", "Right"].map(|namespace| format!("namespace {namespace}\ntheorem identity (n : Nat) : n = n := by\n  -- fr:proof-begin identity\n  sorry\n  -- fr:proof-end identity\nend {namespace}\n")).concat();
    std::fs::write(&path, &source).unwrap();
    let targets = report(&run(root.path(), &list));
    assert_eq!(targets["catalog"].as_array().unwrap().len(), 2);
    sdk_report("ProofTargets", &targets);
    for row in targets["catalog"].as_array().unwrap() {
        let shown = run(
            root.path(),
            &[
                "proof",
                "show",
                row["target"].as_str().unwrap(),
                "--bytes",
                "8192",
            ],
        );
        assert!(shown.status.success(), "{}", report(&shown));
        assert_eq!(report(&shown)["goal"]["id"], row["id"]);
    }
    let ambiguous = run(
        root.path(),
        &[
            "proof",
            "start",
            "Example.lean::identity",
            "--draft",
            ".fr/new-draft",
            "--bytes",
            "8192",
            "--timeout-seconds",
            "30",
        ],
    );
    assert!(!ambiguous.status.success());
    assert!(report(&ambiguous)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("ambiguous"));
    assert!(!root.path().join(".fr/new-draft").exists());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    std::fs::create_dir_all(root.path().join(".lake/packages/dependency")).unwrap();
    let excluded = "-- fr:spec missing.rs::absent @ deadbeef\ndef irrelevant := 1\n";
    std::fs::write(
        root.path().join(".lake/packages/dependency/Generated.lean"),
        excluded,
    )
    .unwrap();
    std::fs::write(root.path().join("lakefile.lean"), excluded).unwrap();
    let scoped = run(
        root.path(),
        &[
            "--no-ignore",
            "proof",
            "list",
            ".",
            "--limit",
            "8",
            "--bytes",
            "8192",
        ],
    );
    assert!(scoped.status.success(), "{}", report(&scoped));
    let scoped = report(&scoped);
    sdk_report("ProofTargets", &scoped);
    assert_eq!(scoped["discovery"]["files"], 1);
    assert_eq!(scoped["discovery"]["source_evidence_fresh"], true);
    std::fs::write(&path, "theorem broken : :=\n").unwrap();
    let unsupported = run(root.path(), &list);
    assert!(!unsupported.status.success());
    assert!(report(&unsupported)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("cannot parse"));
}

#[test]
fn existing_lean_packages_discover_check_and_deliver_the_same_qualified_target() {
    for (package, module, namespace) in [
        ("specs", "Original", "North"),
        ("proofs/renamed", "Moved", "South.Inner"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let package_dir = root.path().join(package);
        std::fs::create_dir_all(&package_dir).unwrap();
        std::fs::create_dir(root.path().join(".fr")).unwrap();
        std::fs::write(
            package_dir.join("lean-toolchain"),
            fun_refactor::spec::LEAN_TOOLCHAIN,
        )
        .unwrap();
        std::fs::write(package_dir.join("lakefile.toml"), format!("name = \"proof-route\"\nversion = \"0.1.0\"\ndefaultTargets = [\"{module}\"]\n[[lean_lib]]\nname = \"{module}\"\n")).unwrap();
        if module == "Moved" {
            std::fs::remove_file(package_dir.join("lakefile.toml")).unwrap();
            std::fs::write(package_dir.join("lakefile.lean"), format!("import Lake\nopen Lake DSL\npackage «proof-route» where\n@[default_target]\nlean_lib {module}\n")).unwrap();
        }
        std::fs::write(package_dir.join("lake-manifest.json"), r#"{"version":"1.1.0","packagesDir":".lake/packages","packages":[],"name":"«proof-route»","lakeDir":".lake"}"#).unwrap();
        let file = format!("{package}/{module}.lean");
        let source = format!("import Std\nnamespace {namespace}\ndef preserve (n : Nat) : Nat := n\ntheorem identity (n : Nat) : preserve n = n := by\n  -- fr:proof-begin legacy-proof\n  sorry\n  -- fr:proof-end legacy-proof\n\ntheorem untouched : True := by trivial\nend {namespace}\n");
        std::fs::write(root.path().join(&file), &source).unwrap();
        declare_check(root.path(), &["lake", "-d", package, "build", "--wfail"]);
        external(root.path(), "git", &["init", "-q"]);
        external(root.path(), "git", &["add", "."]);
        external(
            root.path(),
            "git",
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-qm",
                "seed",
            ],
        );

        let discovered = run(
            root.path(),
            &["proof", "list", package, "--limit", "8", "--bytes", "8192"],
        );
        assert!(discovered.status.success(), "{}", report(&discovered));
        let discovered = report(&discovered);
        sdk_report("ProofTargets", &discovered);
        assert_eq!(discovered["discovery"]["theorems"], 2);
        assert_eq!(discovered["discovery"]["marked_regions"], 1);
        assert_eq!(discovered["discovery"]["unmarked_theorems"], 1);
        let row = &discovered["catalog"][0];
        let target = row["target"].as_str().unwrap();
        assert_eq!(target, format!("{file}::{namespace}.identity"));
        assert_eq!(row["start"][2], target);
        let shown = report(&run(
            root.path(),
            &["proof", "show", target, "--bytes", "8192"],
        ));
        sdk_report("ProofTask", &shown);
        assert_eq!(shown["goal"]["id"], row["id"]);
        for alias in [format!("{file}::identity"), format!("{file}::legacy-proof")] {
            let alias = report(&run(
                root.path(),
                &["proof", "show", &alias, "--bytes", "8192"],
            ));
            assert_eq!(alias["goal"], shown["goal"]);
        }
        std::fs::write(
            root.path().join(&file),
            source.replace("Nat := n", "Nat := n + 0"),
        )
        .unwrap();
        let stale = run(
            root.path(),
            &[
                "proof",
                "list",
                &file,
                "--goal",
                row["id"].as_str().unwrap(),
                "--limit",
                "8",
                "--bytes",
                "8192",
            ],
        );
        assert!(!stale.status.success());
        assert!(report(&stale)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("stale"));
        std::fs::write(root.path().join(&file), &source).unwrap();

        let start = row["start"]
            .as_array()
            .unwrap()
            .iter()
            .map(|argument| argument.as_str().unwrap())
            .collect::<Vec<_>>();
        let started = run(root.path(), &start);
        assert!(started.status.success(), "{}", report(&started));
        sdk_report("ProofState", &report(&started));
        assert_eq!(report(&started)["target"], target);
        assert_eq!(report(&started)["goals"].as_array().unwrap().len(), 1);
        std::fs::write(root.path().join(".fr/proof-tactics"), "exact True.intro\n").unwrap();
        let args = [
            "proof",
            "check",
            target,
            "--draft",
            ".fr/proof-tactics",
            "--bytes",
            "8192",
            "--timeout-seconds",
            "30",
        ];
        let rejected = run(root.path(), &args);
        assert_eq!(rejected.status.code(), Some(1));
        sdk_report("ProofAttempt", &report(&rejected));
        assert_eq!(report(&rejected)["passed"], false);
        assert_eq!(
            std::fs::read_to_string(root.path().join(&file)).unwrap(),
            source
        );
        std::fs::write(root.path().join(".fr/proof-tactics"), "rfl\n").unwrap();
        let checked = run(root.path(), &args);
        assert!(checked.status.success(), "{}", report(&checked));
        sdk_report("ProofAttempt", &report(&checked));
        let saved = run(
            root.path(),
            &[
                "proof",
                "save",
                target,
                "--draft",
                ".fr/proof-tactics",
                "--bytes",
                "8192",
                "--timeout-seconds",
                "30",
                "--deliver",
                "change.patch",
            ],
        );
        assert!(saved.status.success(), "{}", report(&saved));
        let saved = report(&saved);
        assert_eq!(saved["delivery"]["delivered"], true);
        let updated = source.replace("  sorry\n", "  rfl\n");
        assert_eq!(
            std::fs::read_to_string(root.path().join(&file)).unwrap(),
            updated
        );
        let transaction = saved["transaction"].as_u64().unwrap().to_string();
        for (action, expected) in [("undo", &source), ("redo", &updated)] {
            let changed = run(root.path(), &["history", action, &transaction, "--write"]);
            assert!(changed.status.success(), "{}", report(&changed));
            assert_eq!(
                &std::fs::read_to_string(root.path().join(&file)).unwrap(),
                expected
            );
        }
        external(root.path(), "git", &["apply", "--reverse", "change.patch"]);
        assert_eq!(
            std::fs::read_to_string(root.path().join(&file)).unwrap(),
            source
        );
        external(root.path(), "git", &["apply", "change.patch"]);
        assert_eq!(
            std::fs::read_to_string(root.path().join(&file)).unwrap(),
            updated
        );
        external(root.path(), "lake", &["-d", package, "build", "--wfail"]);
        let completed = report(&run(
            root.path(),
            &["proof", "list", package, "--limit", "8", "--bytes", "8192"],
        ));
        assert_eq!(completed["catalog"][0]["target"], target);
        assert_eq!(completed["catalog"][0]["id"], row["id"]);
    }
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(FR)
        .args(["--json", "-C"])
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn report(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{error}: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn project() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("src")).unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::write(
        root.path().join("src/lib.rs"),
        "pub fn keep(value: bool) -> bool { value }\n",
    )
    .unwrap();
    let initialized = run(root.path(), &["spec", "init", "specs", "--write"]);
    assert!(initialized.status.success(), "{}", report(&initialized));
    let plan =
        fun_refactor::spec::formal_plan(root.path(), "src/lib.rs::keep", &["identity".into()])
            .unwrap();
    std::fs::write(
        root.path().join("plan.json"),
        serde_json::to_vec(&plan).unwrap(),
    )
    .unwrap();
    let scaffolded = run(
        root.path(),
        &[
            "spec",
            "scaffold",
            "--from",
            "plan.json",
            "--package",
            "specs",
            "--write",
        ],
    );
    assert!(scaffolded.status.success(), "{}", report(&scaffolded));
    root
}

#[test]
fn proof_start_creates_a_draft_and_returns_the_actual_goal_without_overwriting() {
    let root = project();
    let args = [
        "proof",
        "start",
        TARGET,
        "--draft",
        "./.fr/tactics",
        "--bytes",
        "8192",
        "--timeout-seconds",
        "30",
    ];
    let started = run(root.path(), &args);
    assert!(started.status.success(), "{}", report(&started));
    let state = report(&started);
    assert_eq!(state["operation"], "proof-start");
    assert_eq!(state["target"], TARGET);
    assert_eq!(state["acceptance"], "not-checked");
    assert!(state["library_facts"]["facts"].is_array());
    assert!(
        state["token_budget"]["used_upper_bound"].as_u64().unwrap() <= 8192,
        "{state}"
    );
    assert!(state["goals"][0]["context"]
        .as_str()
        .unwrap()
        .contains("Bool"));
    assert!(state["goals"][0]["goal"]
        .as_str()
        .unwrap()
        .contains("keepModel"));
    std::fs::write(root.path().join(".fr/tactics"), "rfl\n").unwrap();
    let refused = run(root.path(), &args);
    assert!(!refused.status.success());
    assert!(report(&refused)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("existing drafts stay unchanged"));
    assert_eq!(
        std::fs::read_to_string(root.path().join(".fr/tactics")).unwrap(),
        "rfl\n"
    );
}

#[test]
fn a_rejected_check_has_one_json_report_a_failing_exit_and_no_write() {
    let root = project();
    let before = std::fs::read(root.path().join("specs/FrSpecs/SrcLibRsKeep.lean")).unwrap();
    std::fs::write(root.path().join("bad.tactics"), "skip\n").unwrap();
    let rejected = run(
        root.path(),
        &[
            "proof",
            "check",
            TARGET,
            "--draft",
            "bad.tactics",
            "--bytes",
            "8192",
            "--timeout-seconds",
            "30",
        ],
    );
    assert_eq!(rejected.status.code(), Some(1));
    assert_eq!(report(&rejected)["passed"], false);
    assert!(report(&rejected)["receipt"].is_null());
    assert!(rejected.stderr.is_empty());
    assert_eq!(
        std::fs::read(root.path().join("specs/FrSpecs/SrcLibRsKeep.lean")).unwrap(),
        before
    );
}

#[test]
fn one_save_checks_and_writes_then_package_check_and_history_deliver_the_patch() {
    let root = project();
    std::fs::write(root.path().join("ready.tactics"), "rfl\n").unwrap();
    let saved = run(
        root.path(),
        &[
            "proof",
            "save",
            TARGET,
            "--draft",
            "ready.tactics",
            "--bytes",
            "8192",
            "--timeout-seconds",
            "30",
        ],
    );
    assert!(saved.status.success(), "{}", report(&saved));
    let saved = report(&saved);
    assert_eq!(saved["status"], "written");
    assert_eq!(saved["proof_checked"], true);
    let transaction = saved["transaction"].as_u64().unwrap().to_string();
    let checked = Command::new("lake")
        .args(["-d", "specs", "build", "--wfail"])
        .current_dir(root.path())
        .output()
        .unwrap();
    assert!(
        checked.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );
    let delivered = run(
        root.path(),
        &["history", "patch", &transaction, "--output", "change.patch"],
    );
    assert!(delivered.status.success(), "{}", report(&delivered));
    let patch = std::fs::read_to_string(root.path().join("change.patch")).unwrap();
    assert!(patch.contains("SrcLibRsKeep.lean"));
    assert!(patch.contains("+  rfl"));
}

fn declare_check(root: &Path, argv: &[&str]) {
    std::fs::create_dir_all(root.join(".fr")).unwrap();
    let config = serde_json::json!({"schema": 1, "checks": [{
        "name": "package", "argv": argv, "cwd": ".", "timeout_seconds": 120,
        "covers": ["fixed Lean theorem without proof gaps"],
    }]});
    std::fs::write(root.join(".fr/checks.json"), config.to_string()).unwrap();
}

fn save_and_deliver(root: &Path) -> Output {
    std::fs::write(root.join("ready.tactics"), "rfl\n").unwrap();
    run(
        root,
        &[
            "proof",
            "save",
            TARGET,
            "--draft",
            "ready.tactics",
            "--bytes",
            "8192",
            "--timeout-seconds",
            "30",
            "--deliver",
            "change.patch",
        ],
    )
}

#[test]
fn save_with_deliver_checks_the_package_and_writes_the_patch_in_one_call() {
    let root = project();
    declare_check(root.path(), &["lake", "-d", "specs", "build", "--wfail"]);
    let saved = save_and_deliver(root.path());
    assert!(saved.status.success(), "{}", report(&saved));
    let saved = report(&saved);
    assert_eq!(saved["status"], "written");
    assert_eq!(saved["proof_checked"], true);
    assert_eq!(saved["delivery"]["delivered"], true);
    assert_eq!(saved["delivery"]["checks"]["passed"], true);
    assert_eq!(
        saved["delivery"]["transactions"],
        serde_json::json!([saved["transaction"]])
    );
    let patch = std::fs::read_to_string(root.path().join("change.patch")).unwrap();
    assert!(patch.contains("SrcLibRsKeep.lean"));
    assert!(patch.contains("+  rfl"));
}

#[test]
fn save_with_deliver_keeps_the_proof_but_writes_no_patch_when_a_check_fails() {
    let root = project();
    declare_check(root.path(), &["false"]);
    let saved = save_and_deliver(root.path());
    assert_eq!(saved.status.code(), Some(1), "{}", report(&saved));
    let saved = report(&saved);
    assert_eq!(saved["status"], "written");
    assert_eq!(saved["delivery"]["delivered"], false);
    assert_eq!(saved["delivery"]["stage"], "checks");
    assert!(!root.path().join("change.patch").exists());
}

#[test]
fn argument_errors_honor_json_and_do_not_create_a_draft() {
    let root = tempfile::tempdir().unwrap();
    let invalid = run(
        root.path(),
        &[
            "proof",
            "start",
            "wrong-target",
            "--draft",
            "draft.tactics",
            "--bytes",
            "4096",
        ],
    );
    assert_eq!(invalid.status.code(), Some(2));
    assert_eq!(report(&invalid)["error"]["kind"], "invalid-input");
    assert!(invalid.stderr.is_empty());
    assert!(!root.path().join("draft.tactics").exists());
    for missing_command in [&[][..], &["proof"][..]] {
        let incomplete = run(root.path(), missing_command);
        assert_eq!(incomplete.status.code(), Some(2));
        assert_eq!(report(&incomplete)["error"]["kind"], "invalid-input");
        assert!(incomplete.stderr.is_empty());
    }
}

#[test]
fn project_queries_have_text_for_people_and_json_for_programs() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("example.py"),
        "def greet(name):\n    return name\n",
    )
    .unwrap();
    let text = Command::new(FR)
        .arg("-C")
        .arg(root.path())
        .args(["project", "find", "greet", "--limit", "1"])
        .output()
        .unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("Scan root:"));
    assert!(text.contains("Result 1:"));
    assert!(text.contains("greet"));
    assert!(serde_json::from_str::<Value>(&text).is_err());
    let structured = run(root.path(), &["project", "find", "greet", "--limit", "1"]);
    assert!(structured.status.success());
    assert_eq!(report(&structured)["page"]["returned"], 1);
}

#[cfg(unix)]
#[test]
fn stalled_dependencies_and_compiler_stop_without_a_receipt_or_source_edit() {
    use std::os::unix::fs::PermissionsExt;
    let root = project();
    let model = root.path().join("specs/FrSpecs/SrcLibRsKeep.lean");
    let before = std::fs::read(&model).unwrap();
    std::fs::write(root.path().join("ready.tactics"), "rfl\n").unwrap();
    let tools = root.path().join("fake-tools");
    std::fs::create_dir(&tools).unwrap();
    let lake = tools.join("lake");
    std::fs::write(
        &lake,
        "#!/bin/sh\nif [ \"$1\" = \"$FR_TEST_BLOCK_STAGE\" ]; then\n  printf '%s' \"$$\" > \"$FR_TEST_PROCESS_PID\"\n  exec sleep 30\nfi\nexit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&lake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut paths = vec![tools];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let path = std::env::join_paths(paths).unwrap();
    for stage in ["build", "env"] {
        let pid_file = root.path().join(format!("{stage}.pid"));
        let started = std::time::Instant::now();
        let stopped = Command::new(FR)
            .args(["--json", "-C"])
            .arg(root.path())
            .args([
                "proof",
                "check",
                TARGET,
                "--draft",
                "ready.tactics",
                "--bytes",
                "8192",
                "--timeout-seconds",
                "1",
            ])
            .env("PATH", &path)
            .env("FR_TEST_BLOCK_STAGE", stage)
            .env("FR_TEST_PROCESS_PID", &pid_file)
            .output()
            .unwrap();
        assert_eq!(stopped.status.code(), Some(1));
        assert!(report(&stopped)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("shared deadline"));
        assert!(report(&stopped)["receipt"].is_null());
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        let pid = std::fs::read_to_string(pid_file).unwrap();
        assert!(!Command::new("kill")
            .args(["-0", &pid])
            .output()
            .unwrap()
            .status
            .success());
        assert_eq!(std::fs::read(&model).unwrap(), before);
    }
}
