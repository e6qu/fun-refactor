use super::super::{target, workspace};
use crate::browser_handoff::{sha256, Bundle, Source, MAX_BYTES};
use crate::git_patch::{self, Snapshot};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[derive(Serialize)]
struct Conflict<'a> {
    path: &'a str,
    reason: &'static str,
}

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    schema: &'static str,
    scope: &'static str,
    checked_files: usize,
    patch_sha256: &'a str,
    matches_browser_basis: bool,
    conflict_count: usize,
    conflicts: Vec<Conflict<'a>>,
}

pub(crate) fn read(root: &Path, path: &Path) -> Result<Bundle> {
    let file = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    ensure!(
        fs::metadata(&file)?.is_file(),
        "browser handoff must be a regular file"
    );
    Bundle::decode(&crate::vfs::read_bounded(file, MAX_BYTES)?)
}

fn source(root: &Path, expected: &Source, changed: bool) -> Result<String, &'static str> {
    let file = target(root, Path::new(&expected.path)).map_err(|_| "unsafe-path")?;
    let metadata = fs::symlink_metadata(&file).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            "missing"
        } else {
            "unreadable"
        }
    })?;
    if !metadata.is_file() || (changed && metadata.permissions().mode() & 0o100 != 0) {
        return Err("unsupported-file");
    }
    if metadata.len() != expected.bytes as u64 {
        return Err("changed");
    }
    let content =
        crate::vfs::read_to_string_bounded(file, expected.bytes).map_err(|_| "changed")?;
    if sha256(content.as_bytes()) != expected.sha256 {
        return Err("changed");
    }
    Ok(content)
}

fn absent(root: &Path, path: &str) -> Result<(), &'static str> {
    let file = target(root, Path::new(path)).map_err(|_| "unsafe-path")?;
    match fs::symlink_metadata(file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Ok(_) => Err("occupied"),
        Err(_) => Err("unreadable"),
    }
}

fn snapshot(content: &str) -> Snapshot<'_> {
    Snapshot {
        content,
        mode: 0o644,
        symlink: false,
    }
}

pub(crate) fn check<'a>(root: &Path, bundle: &'a Bundle) -> Result<(Report<'a>, Option<String>)> {
    let root = workspace(root)?;
    ensure!(root.is_dir(), "browser handoff needs a receiving directory");
    let mut report = Report {
        schema: "fr-browser-handoff-check-1",
        scope: "loaded-browser-files-and-new-paths",
        checked_files: 0,
        patch_sha256: &bundle.body.patch_sha256,
        matches_browser_basis: false,
        conflict_count: 0,
        conflicts: Vec::new(),
    };
    let mut conflicts = |path: &'a str, reason| {
        report.conflict_count += 1;
        if report.conflicts.len() < 32 {
            report.conflicts.push(Conflict { path, reason });
        }
    };
    let basis: BTreeSet<_> = bundle
        .body
        .sources
        .iter()
        .map(|s| s.path.as_str())
        .collect();
    let changed: BTreeSet<_> = bundle
        .body
        .changes
        .iter()
        .map(|c| c.path.as_str())
        .collect();
    let mut before = BTreeMap::new();
    for expected in &bundle.body.sources {
        report.checked_files += 1;
        let path = expected.path.as_str();
        let touched = changed.contains(path);
        match source(&root, expected, touched) {
            Ok(content) if touched => {
                before.insert(path, content);
            }
            Ok(_) => {}
            Err(reason) => conflicts(path, reason),
        }
    }
    for path in changed.difference(&basis) {
        report.checked_files += 1;
        if let Err(reason) = absent(&root, path) {
            conflicts(path, reason);
        }
    }
    if report.conflict_count != 0 {
        return Ok((report, None));
    }
    let changes = bundle
        .body
        .changes
        .iter()
        .map(|change| git_patch::Change {
            path: Path::new(&change.path),
            before: before.get(change.path.as_str()).map(|text| snapshot(text)),
            after: change.after.text().map(snapshot),
        })
        .collect::<Vec<_>>();
    let patch = git_patch::render(&changes, false)?;
    ensure!(
        sha256(patch.as_bytes()) == bundle.body.patch_sha256,
        "browser patch digest mismatch"
    );
    report.matches_browser_basis = true;
    Ok((report, Some(patch)))
}
