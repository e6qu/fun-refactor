use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_FILES: usize = 4096;
pub(crate) const SCHEMA: &str = "fr-browser-handoff-1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub(crate) path: String,
    pub(crate) bytes: usize,
    pub(crate) sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    pub(crate) path: String,
    pub(crate) after: FileState,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum FileState {
    Text { content: String },
    Absent,
}

impl FileState {
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::Text { content } => Some(content),
            Self::Absent => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub(crate) schema: String,
    pub(crate) sources: Vec<Source>,
    pub(crate) changes: Vec<Change>,
    pub(crate) patch_sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    pub(crate) body: Body,
    digest: String,
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn digest(body: &Body) -> Result<String> {
    let canonical = serde_json::to_vec(&serde_json::to_value(body)?)?;
    Ok(format!("frbh1:{}", sha256(&canonical)))
}

fn path_ok(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && !part.eq_ignore_ascii_case(".git")
                && !part.eq_ignore_ascii_case(".fr-history")
        })
}

fn is_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}

fn validate(body: &Body) -> Result<()> {
    ensure!(body.schema == SCHEMA, "unsupported browser handoff schema");
    ensure!(is_hash(&body.patch_sha256), "invalid browser patch digest");
    ensure!(!body.changes.is_empty(), "browser handoff has no changes");
    ensure!(
        body.sources.len() <= MAX_FILES && body.changes.len() <= MAX_FILES,
        "browser handoff exceeds its path limit"
    );
    let mut basis = BTreeSet::new();
    let mut folded = BTreeSet::new();
    let mut bytes = 0usize;
    for entry in &body.sources {
        ensure!(path_ok(&entry.path), "invalid browser source path");
        ensure!(
            basis.insert(entry.path.as_str()),
            "duplicate browser source path"
        );
        ensure!(
            folded.insert(entry.path.to_lowercase()),
            "ambiguous browser source path"
        );
        ensure!(is_hash(&entry.sha256), "invalid browser source digest");
        ensure!(
            entry.bytes <= MAX_BYTES - bytes,
            "browser source limit is 4 MiB"
        );
        bytes += entry.bytes;
    }
    let mut changed = BTreeSet::new();
    for change in &body.changes {
        ensure!(path_ok(&change.path), "invalid browser change path");
        ensure!(
            changed.insert(change.path.as_str()),
            "duplicate browser change path"
        );
        if !basis.contains(change.path.as_str()) {
            ensure!(
                folded.insert(change.path.to_lowercase()),
                "ambiguous browser change path"
            );
            ensure!(
                change.after.text().is_some(),
                "browser handoff deletes an absent file"
            );
        }
        ensure!(
            change.after.text().is_none_or(|text| !text.contains('\0')),
            "browser handoff requires text without NUL"
        );
    }
    ensure!(
        folded.len() <= MAX_FILES,
        "browser handoff exceeds its path limit"
    );
    Ok(())
}

#[cfg(feature = "wasm")]
impl Source {
    pub(crate) fn from_text(path: String, text: &str) -> Self {
        Self {
            path,
            bytes: text.len(),
            sha256: sha256(text.as_bytes()),
        }
    }
}

impl Bundle {
    #[cfg(feature = "wasm")]
    pub(crate) fn encode(body: Body) -> Result<String> {
        validate(&body)?;
        let digest = digest(&body)?;
        let output = serde_json::to_string(&Self { body, digest })?;
        ensure!(output.len() <= MAX_BYTES, "browser handoff exceeds 4 MiB");
        Ok(output)
    }

    #[cfg(feature = "cli")]
    pub(crate) fn decode(input: &[u8]) -> Result<Self> {
        ensure!(input.len() <= MAX_BYTES, "browser handoff exceeds 4 MiB");
        let bundle: Self = serde_json::from_slice(input)?;
        validate(&bundle.body)?;
        ensure!(
            digest(&bundle.body)? == bundle.digest,
            "browser handoff digest mismatch"
        );
        Ok(bundle)
    }
}
