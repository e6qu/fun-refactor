use super::{
    check, lock, snapshot, store_record, sync_ancestors, target, workspace, Change, History,
    Snapshot, SnapshotKind,
};
use crate::edit::{CommitLocks, FileChange};
use anyhow::{bail, Context, Result};
use clap::{Subcommand, ValueEnum};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) mod browser_handoff;

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "Review exact replacements in one bounded UTF-8 text file.")]
    Replace {
        path: PathBuf,
        #[arg(long, help = "Exact nonempty text to replace.")]
        before: String,
        #[arg(
            long,
            help = "Literal replacement text, including an explicit empty value for deletion."
        )]
        after: String,
        #[arg(
            long,
            help = "Required number of nonoverlapping matches, from 1 through 500."
        )]
        matches: usize,
        #[arg(long)]
        write: bool,
    },
    #[command(about = "Record an exact file move to a currently absent path.")]
    Move {
        #[arg(help = "Workspace-relative source file path.")]
        source: PathBuf,
        #[arg(help = "Workspace-relative destination file path.")]
        destination: PathBuf,
        #[arg(long, help = "Apply the transaction after checking both snapshots.")]
        write: bool,
    },
    #[command(about = "Record deletion of explicit regular text files.")]
    Delete {
        #[arg(required = true, help = "Workspace-relative file paths, at most 500.")]
        paths: Vec<PathBuf>,
        #[arg(long, help = "Apply the transaction after checking its snapshots.")]
        write: bool,
    },
    #[command(about = "Record an owner-execute permission change without changing content.")]
    Executable {
        #[arg(required = true, help = "Workspace-relative file paths, at most 500.")]
        paths: Vec<PathBuf>,
        #[arg(long, value_enum, help = "Set or clear only the owner-execute bit.")]
        set: Executable,
        #[arg(long, help = "Apply the transaction after checking its snapshots.")]
        write: bool,
    },
    #[command(about = "Record creation or replacement of one UTF-8 symlink.")]
    Symlink {
        #[arg(help = "Workspace-relative path to create or replace.")]
        path: PathBuf,
        #[arg(
            long,
            allow_hyphen_values = true,
            help = "Literal symlink target, which may be dangling or absolute."
        )]
        target: String,
        #[arg(long, help = "Apply the transaction after checking its snapshot.")]
        write: bool,
    },
}

#[derive(Clone, Copy, Debug, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Executable {
    On,
    Off,
}

#[derive(Clone, Copy)]
enum Operation<'a> {
    Replace {
        before: &'a str,
        after: &'a str,
        matches: usize,
    },
    Delete,
    Executable(Executable),
    Symlink(&'a str),
}

pub fn move_admitted(
    source_exists: bool,
    destination_exists: bool,
    distinct_paths: bool,
    source_supported: bool,
) -> bool {
    source_exists && !destination_exists && distinct_paths && source_supported
}

fn plan_move(root: &Path, source: &Path, destination: &Path) -> Result<Vec<Change>> {
    source.to_str().context("file paths must use UTF-8")?;
    destination.to_str().context("file paths must use UTF-8")?;
    let source_path = target(root, source)?;
    let destination_path = target(root, destination)?;
    let distinct_paths = source_path != destination_path;
    let before = snapshot(&source_path)?;
    let destination_before = snapshot(&destination_path)?;
    let source_supported = before
        .as_ref()
        .is_some_and(|snapshot| !snapshot.content.contains('\0'));
    if !move_admitted(
        before.is_some(),
        destination_before.is_some(),
        distinct_paths,
        source_supported,
    ) {
        if !distinct_paths {
            bail!("file move source and destination must differ.");
        }
        if before.is_none() {
            bail!("file move source does not exist: {}.", source.display());
        }
        if destination_before.is_some() {
            bail!(
                "file move destination already exists: {}.",
                destination.display()
            );
        }
        bail!(
            "file moves require text without NUL bytes: {}.",
            source.display()
        );
    }
    let moved = before.expect("admission requires a source snapshot");
    let mut changes = vec![
        Change {
            path: source_path.strip_prefix(root)?.to_path_buf(),
            before: Some(moved.clone()),
            after: None,
        },
        Change {
            path: destination_path.strip_prefix(root)?.to_path_buf(),
            before: None,
            after: Some(moved),
        },
    ];
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

fn plan(root: &Path, paths: &[PathBuf], operation: Operation<'_>) -> Result<Vec<Change>> {
    if paths.is_empty() || paths.len() > 500 {
        bail!("file operations require between 1 and 500 explicit paths");
    }
    let mut seen = BTreeSet::new();
    let mut changes = Vec::new();
    for path in paths {
        path.to_str().context("file paths must use UTF-8")?;
        let absolute = target(root, path)?;
        if !seen.insert(absolute.clone()) {
            bail!("duplicate file target {}", path.display());
        }
        if let Operation::Replace {
            before,
            after,
            matches,
        } = operation
        {
            if before.is_empty()
                || before == after
                || before.contains('\0')
                || after.contains('\0')
                || before.len() + after.len() > 65_536
                || !(1..=500).contains(&matches)
            {
                bail!("replacement needs distinct bounded UTF-8 text and 1 through 500 explicit matches");
            }
            if std::fs::symlink_metadata(&absolute)?.len() > 65_536 {
                bail!("text replacement source exceeds 64 KiB");
            }
        }
        let before = snapshot(&absolute)?;
        if before
            .as_ref()
            .is_some_and(|snapshot| snapshot.content.contains('\0'))
        {
            bail!(
                "file operations require text without NUL bytes: {}",
                path.display()
            );
        }
        let after = match operation {
            Operation::Replace {
                before: expected,
                after: replacement,
                matches,
            } => {
                let original = before
                    .as_ref()
                    .context("text replacement needs an existing file")?;
                if original.kind != SnapshotKind::Regular {
                    bail!("text replacement requires a regular file");
                }
                let actual = original.content.matches(expected).count();
                if actual != matches {
                    bail!("text replacement expected {matches} matches; found {actual}");
                }
                let bytes =
                    original.content.len() - expected.len() * actual + replacement.len() * actual;
                if bytes > 65_536 {
                    bail!("text replacement result exceeds 64 KiB");
                }
                let mut updated = original.clone();
                updated.content = original.content.replace(expected, replacement);
                Some(updated)
            }
            Operation::Delete => {
                before
                    .as_ref()
                    .with_context(|| format!("file does not exist: {}", path.display()))?;
                None
            }
            Operation::Executable(executable) => {
                let mut after = before
                    .clone()
                    .with_context(|| format!("file does not exist: {}", path.display()))?;
                if after.kind != SnapshotKind::Regular {
                    bail!(
                        "executable mode requires a regular file: {}",
                        path.display()
                    );
                }
                after.mode =
                    super::owner_executable_mode(after.mode, matches!(executable, Executable::On));
                Some(after)
            }
            Operation::Symlink(link_target) => {
                super::validate_symlink_target(link_target)?;
                Some(Snapshot {
                    content: link_target.to_owned(),
                    mode: 0,
                    kind: SnapshotKind::Symlink,
                })
            }
        };
        changes.push(Change {
            path: absolute.strip_prefix(root)?.to_path_buf(),
            before,
            after,
        });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

pub(super) const EXACT_REPLACEMENT: &str = "single-file-replacement";

fn persist(root: &Path, changes: Vec<Change>, apply: bool, validation: &str) -> Result<u64> {
    let _lock = lock(root)?;
    let mut history = History::read(root)?;
    history.ensure_ready()?;
    let paths = changes
        .iter()
        .map(|change| target(root, &change.path))
        .collect::<Result<Vec<_>>>()?;
    let guards = paths
        .iter()
        .map(|path| FileChange {
            path,
            original: "",
            updated: "lock",
        })
        .collect::<Vec<_>>();
    let _locks = CommitLocks::acquire(&guards)?;
    for path in &paths {
        sync_ancestors(root, path.parent().unwrap())?;
    }
    check(root, &changes, false)?;
    store_record(&mut history, changes, apply, validation, None).map(|result| result.id)
}

pub fn execute(root: &Path, command: &Command, save_plan: bool) -> Result<Value> {
    if let Command::Move {
        source,
        destination,
        write,
    } = command
    {
        if *write && save_plan {
            bail!("choose --save-plan or --write, not both");
        }
        let root = workspace(root)?;
        root.to_str().context("workspace root must use UTF-8")?;
        History::read(&root)?.ensure_ready()?;
        let planned = plan_move(&root, source, destination)?;
        let basis = super::basis(&planned)?;
        let entries = planned
            .iter()
            .map(|change| {
                json!({
                    "path": change.path,
                    "changed": true,
                    "before_exists": change.before.is_some(),
                    "after_exists": change.after.is_some(),
                    "before_mode": change.before.as_ref().and_then(Snapshot::reported_mode),
                    "after_mode": change.after.as_ref().and_then(Snapshot::reported_mode),
                    "before_kind": change.before.as_ref().map(|snapshot| snapshot.kind),
                    "after_kind": change.after.as_ref().map(|snapshot| snapshot.kind),
                    "bytes": change.before.as_ref().or(change.after.as_ref()).map_or(0, |snapshot| snapshot.content.len()),
                })
            })
            .collect::<Vec<_>>();
        let transaction = if *write || save_plan {
            Some(persist(&root, planned, *write, "file-snapshots")?)
        } else {
            None
        };
        return Ok(json!({
            "schema": 1,
            "workspace_root": root,
            "operation": "move",
            "source": source,
            "destination": destination,
            "validation": "file-snapshots",
            "basis": basis,
            "transaction": transaction,
            "applied": *write && transaction.is_some(),
            "saved": save_plan && transaction.is_some(),
            "requested": 2,
            "changed": 2,
            "entries": entries,
        }));
    }
    let one_path;
    let (paths, operation, write, name, set, link_target) = match command {
        Command::Replace {
            path,
            before,
            after,
            matches,
            write,
        } => {
            one_path = vec![path.clone()];
            (
                &one_path,
                Operation::Replace {
                    before,
                    after,
                    matches: *matches,
                },
                *write,
                "replace",
                None,
                None,
            )
        }
        Command::Move { .. } => unreachable!(),
        Command::Delete { paths, write } => {
            (paths, Operation::Delete, *write, "delete", None, None)
        }
        Command::Executable { paths, set, write } => (
            paths,
            Operation::Executable(*set),
            *write,
            "executable",
            Some(*set),
            None,
        ),
        Command::Symlink {
            path,
            target,
            write,
        } => {
            one_path = vec![path.clone()];
            (
                &one_path,
                Operation::Symlink(target),
                *write,
                "symlink",
                None,
                Some(target),
            )
        }
    };
    if write && save_plan {
        bail!("choose --save-plan or --write, not both");
    }
    let root = workspace(root)?;
    root.to_str().context("workspace root must use UTF-8")?;
    History::read(&root)?.ensure_ready()?;
    let planned = plan(&root, paths, operation)?;
    let entries = planned.iter().map(|change| json!({
        "path": change.path, "changed": change.before != change.after,
        "before_exists": change.before.is_some(), "after_exists": change.after.is_some(),
        "before_mode": change.before.as_ref().and_then(Snapshot::reported_mode), "after_mode": change.after.as_ref().and_then(Snapshot::reported_mode),
        "before_kind": change.before.as_ref().map(|s| s.kind), "after_kind": change.after.as_ref().map(|s| s.kind),
        "bytes": change.before.as_ref().map_or(0, |s| s.content.len())
    })).collect::<Vec<_>>();
    let changes = planned
        .into_iter()
        .filter(|c| c.before != c.after)
        .collect::<Vec<_>>();
    let changed = changes.len();
    let basis = super::basis(&changes)?;
    let validation = if name == "replace" {
        EXACT_REPLACEMENT
    } else {
        "file-snapshots"
    };
    let transaction = if changed > 0 && (write || save_plan) {
        Some(persist(&root, changes, write, validation)?)
    } else {
        None
    };
    let mut report = json!({
        "schema": 1, "workspace_root": root, "operation": name,
        "set": set, "target": link_target, "mode_scope": set.map(|_| "owner-execute"), "validation": validation,
        "basis": basis, "transaction": transaction, "applied": write && transaction.is_some(),
        "saved": save_plan && transaction.is_some(), "requested": paths.len(), "changed": changed, "entries": entries
    });
    if let Operation::Replace {
        before,
        after,
        matches,
    } = operation
    {
        report["replacement"] = json!({"before": before, "after": after, "matches": matches});
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{act, Action, FAULT};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn text_replacement_review_apply_undo_redo_preserves_modes_and_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("api.rst");
        fs::write(&path, "λ clamp\nclamp\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o1640)).unwrap();
        let original = snapshot(&path).unwrap();
        let command = Command::Replace {
            path: "api.rst".into(),
            before: "clamp".into(),
            after: "clamp_value".into(),
            matches: 2,
            write: false,
        };
        let preview = execute(dir.path(), &command, false).unwrap();
        assert_eq!(preview["changed"], 1);
        assert!(preview["transaction"].is_null());
        assert_eq!(snapshot(&path).unwrap(), original);
        assert_eq!(
            execute(dir.path(), &command, true).unwrap()["transaction"],
            1
        );
        assert_eq!(snapshot(&path).unwrap(), original);
        act(dir.path(), Action::Apply, 1, true).unwrap();
        let changed = snapshot(&path).unwrap();
        assert_eq!(
            changed.as_ref().unwrap().content,
            "λ clamp_value\nclamp_value\n"
        );
        assert_eq!(
            changed.as_ref().unwrap().mode,
            original.as_ref().unwrap().mode
        );
        act(dir.path(), Action::Undo, 1, true).unwrap();
        assert_eq!(snapshot(&path).unwrap(), original);
        act(dir.path(), Action::Redo, 1, true).unwrap();
        assert_eq!(snapshot(&path).unwrap(), changed);
    }

    #[test]
    fn text_replacement_refuses_wrong_counts_bounds_links_and_stale_reviews() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join("api.rst");
        fs::write(&path, "clamp clamp\n").unwrap();
        for (before, after, matches) in [
            ("clamp", "new", 1),
            ("", "new", 2),
            ("clamp", "clamp", 2),
            ("clamp", "new", 0),
            ("clamp", "new", 501),
            ("clamp", "\0", 2),
        ] {
            let command = Command::Replace {
                path: "api.rst".into(),
                before: before.into(),
                after: after.into(),
                matches,
                write: true,
            };
            assert!(execute(root, &command, false).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), "clamp clamp\n");
            assert!(History::read(root).unwrap().records.is_empty());
        }
        std::os::unix::fs::symlink("api.rst", root.join("link")).unwrap();
        assert!(plan(
            root,
            &["link".into()],
            Operation::Replace {
                before: "api",
                after: "other",
                matches: 1
            }
        )
        .is_err());
        fs::write(&path, "x".repeat(65_537)).unwrap();
        assert!(plan(
            root,
            &["api.rst".into()],
            Operation::Replace {
                before: "x",
                after: "",
                matches: 1
            }
        )
        .is_err());
        fs::write(&path, "x".repeat(65_536)).unwrap();
        assert!(plan(
            root,
            &["api.rst".into()],
            Operation::Replace {
                before: &"x".repeat(65_536),
                after: "y",
                matches: 1
            }
        )
        .is_err());
        fs::write(&path, "x".repeat(65_535) + "z").unwrap();
        assert!(plan(
            root,
            &["api.rst".into()],
            Operation::Replace {
                before: "z",
                after: "zz",
                matches: 1
            }
        )
        .is_err());
        fs::write(&path, "clamp\n").unwrap();
        let command = Command::Replace {
            path: "api.rst".into(),
            before: "clamp".into(),
            after: "clamp_value".into(),
            matches: 1,
            write: false,
        };
        execute(root, &command, true).unwrap();
        fs::write(&path, "newer work\n").unwrap();
        assert!(act(root, Action::Apply, 1, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "newer work\n");
    }

    fn setup(root: &Path, executable: bool, action: Action) {
        for (name, content) in [("first.txt", "before λ\n"), ("second.txt", "")] {
            fs::write(root.join(name), content).unwrap();
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o1640)).unwrap();
        }
        let paths = vec!["first.txt".into(), "second.txt".into()];
        let command = if executable {
            Command::Executable {
                paths,
                set: Executable::On,
                write: false,
            }
        } else {
            Command::Delete {
                paths,
                write: false,
            }
        };
        assert_eq!(execute(root, &command, true).unwrap()["transaction"], 1);
        if action != Action::Apply {
            act(root, Action::Apply, 1, true).unwrap();
        }
        if action == Action::Redo {
            act(root, Action::Undo, 1, true).unwrap();
        }
    }

    fn current(root: &Path) -> Vec<Option<crate::history::Snapshot>> {
        ["first.txt", "second.txt"]
            .iter()
            .map(|name| snapshot(&root.join(name)).unwrap())
            .collect()
    }

    #[test]
    fn handled_file_operation_failures_restore_every_write_boundary() {
        for executable in [false, true] {
            for action in [Action::Apply, Action::Undo, Action::Redo] {
                for index in 0..2 {
                    let dir = tempfile::tempdir().unwrap();
                    setup(dir.path(), executable, action);
                    let before = current(dir.path());
                    FAULT.with(|fault| fault.set(Some((index, false))));
                    assert!(act(dir.path(), action, 1, true).is_err());
                    assert_eq!(current(dir.path()), before);
                    assert!(History::read(dir.path()).unwrap().pending.is_none());
                }
            }
        }
    }

    #[test]
    fn interrupted_file_operations_recover_every_write_boundary() {
        if let Ok(root) = std::env::var("FR_FILE_CRASH_ROOT") {
            let index = std::env::var("FR_FILE_CRASH_INDEX")
                .unwrap()
                .parse()
                .unwrap();
            let action = match std::env::var("FR_FILE_CRASH_ACTION").unwrap().as_str() {
                "undo" => Action::Undo,
                "redo" => Action::Redo,
                _ => Action::Apply,
            };
            FAULT.with(|fault| fault.set(Some((index, true))));
            act(Path::new(&root), action, 1, true).unwrap();
            panic!("crash point did not run");
        }
        for executable in [false, true] {
            for action in [Action::Apply, Action::Undo, Action::Redo] {
                for index in 0..2 {
                    let dir = tempfile::tempdir().unwrap();
                    setup(dir.path(), executable, action);
                    let before = current(dir.path());
                    let output = std::process::Command::new(std::env::current_exe().unwrap())
                        .args(["--exact", "history::files::tests::interrupted_file_operations_recover_every_write_boundary", "--nocapture"])
                        .env("FR_FILE_CRASH_ROOT", dir.path()).env("FR_FILE_CRASH_INDEX", index.to_string())
                        .env("FR_FILE_CRASH_ACTION", format!("{action:?}").to_lowercase()).output().unwrap();
                    assert_eq!(
                        output.status.code(),
                        Some(77),
                        "{}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    assert!(History::read(dir.path()).unwrap().pending.is_some());
                    assert!(act(dir.path(), action, 1, true).is_err());
                    act(dir.path(), Action::Recover, 1, false).unwrap();
                    act(dir.path(), Action::Recover, 1, true).unwrap();
                    assert_eq!(current(dir.path()), before);
                    assert!(History::read(dir.path()).unwrap().pending.is_none());
                }
            }
        }
    }

    #[test]
    fn recording_rechecks_prepared_snapshots_before_saving() {
        for drift in 0..3 {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().canonicalize().unwrap();
            fs::write(root.join("file.txt"), "before\n").unwrap();
            fs::set_permissions(root.join("file.txt"), fs::Permissions::from_mode(0o640)).unwrap();
            let changes = plan(&root, &["file.txt".into()], Operation::Delete).unwrap();
            match drift {
                0 => fs::write(root.join("file.txt"), "after\n").unwrap(),
                1 => fs::set_permissions(root.join("file.txt"), fs::Permissions::from_mode(0o600))
                    .unwrap(),
                _ => fs::remove_file(root.join("file.txt")).unwrap(),
            }
            let before = snapshot(&root.join("file.txt")).unwrap();
            assert!(persist(&root, changes, true, "file-snapshots").is_err());
            assert_eq!(snapshot(&root.join("file.txt")).unwrap(), before);
            assert!(History::read(&root).unwrap().records.is_empty());
        }
    }

    fn setup_symlink(root: &Path, action: Action) {
        fs::write(root.join("entry"), "regular\n").unwrap();
        fs::set_permissions(root.join("entry"), fs::Permissions::from_mode(0o640)).unwrap();
        let command = Command::Symlink {
            path: "entry".into(),
            target: "missing-target".into(),
            write: false,
        };
        assert_eq!(execute(root, &command, true).unwrap()["transaction"], 1);
        if action != Action::Apply {
            act(root, Action::Apply, 1, true).unwrap();
        }
        if action == Action::Redo {
            act(root, Action::Undo, 1, true).unwrap();
        }
    }

    #[test]
    fn handled_symlink_failures_restore_each_transition() {
        for action in [Action::Apply, Action::Undo, Action::Redo] {
            let dir = tempfile::tempdir().unwrap();
            setup_symlink(dir.path(), action);
            let before = snapshot(&dir.path().join("entry")).unwrap();
            FAULT.with(|fault| fault.set(Some((0, false))));
            assert!(act(dir.path(), action, 1, true).is_err());
            assert_eq!(snapshot(&dir.path().join("entry")).unwrap(), before);
            assert!(History::read(dir.path()).unwrap().pending.is_none());
        }
    }

    #[test]
    fn interrupted_symlink_transitions_recover() {
        if let Ok(root) = std::env::var("FR_SYMLINK_CRASH_ROOT") {
            let action = match std::env::var("FR_SYMLINK_CRASH_ACTION").unwrap().as_str() {
                "undo" => Action::Undo,
                "redo" => Action::Redo,
                _ => Action::Apply,
            };
            FAULT.with(|fault| fault.set(Some((0, true))));
            act(Path::new(&root), action, 1, true).unwrap();
            panic!("crash point did not run");
        }
        for action in [Action::Apply, Action::Undo, Action::Redo] {
            let dir = tempfile::tempdir().unwrap();
            setup_symlink(dir.path(), action);
            let before = snapshot(&dir.path().join("entry")).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "history::files::tests::interrupted_symlink_transitions_recover",
                    "--nocapture",
                ])
                .env("FR_SYMLINK_CRASH_ROOT", dir.path())
                .env(
                    "FR_SYMLINK_CRASH_ACTION",
                    format!("{action:?}").to_lowercase(),
                )
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(77),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(History::read(dir.path()).unwrap().pending.is_some());
            act(dir.path(), Action::Recover, 1, false).unwrap();
            act(dir.path(), Action::Recover, 1, true).unwrap();
            assert_eq!(snapshot(&dir.path().join("entry")).unwrap(), before);
            assert!(History::read(dir.path()).unwrap().pending.is_none());
        }
    }
}
