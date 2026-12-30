//! Copy-paste detection: the same code, written twice.

use crate::index::Index;
use crate::lang::Language;
use crate::model::FactGap;
use crate::parse::Parsers;
use crate::span::{LineIndex, Span};
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod relation;
mod runs;

pub use relation::Relation;

/// One occurrence of duplicated code.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Clone {
    pub file: PathBuf,
    pub span: Span,
    /// First and last line it covers, 1-based and inclusive.
    pub start_line: usize,
    pub end_line: usize,
    /// The columns to go with them, so this is a range `fr extract` accepts.
    pub start_col: usize,
    pub end_col: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A set of places that all say the same thing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CloneClass {
    pub language: Language,
    /// Tokens in each instance, the size of the duplication.
    pub tokens: usize,
    pub relation: Relation,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<String>,
    /// Every occurrence, in scan order.
    pub instances: Vec<Clone>,
}

impl CloneClass {
    pub fn apart_described(&self) -> Option<String> {
        let names = self.apart.join(", ");
        (!names.is_empty()).then(|| format!("The copies read different definitions of {names}."))
    }

    /// Tokens one factoring would take out of the file.
    pub fn redundant_tokens(&self) -> usize {
        self.tokens * (self.instances.len() - 1)
    }
}

/// What counts as a duplicate.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Smallest clone to report, in tokens.
    pub min_tokens: Option<usize>,
    /// Require identifiers and literals to match, not only the structure.
    pub exact: bool,
    /// Restrict the report to these languages.
    pub languages: Vec<Language>,
    /// Restrict the report to these path prefixes.
    pub paths: Vec<PathBuf>,
}

impl Options {
    /// The floor for one language, where the caller stated none.
    fn floor_for(&self, language: Language) -> usize {
        match (self.min_tokens, language.class()) {
            (Some(stated), _) => stated,
            (None, crate::lang::LanguageClass::Imperative) => 60,
            (None, crate::lang::LanguageClass::Config) => 30,
        }
    }
}

/// A subtree, hashed and located.
struct Candidate {
    hash: u64,
    file_index: usize,
    span: Span,
    tokens: usize,
    /// Depth from the file root, so parents are considered before their children.
    depth: usize,
}

/// Find duplicated code across the workspace.
pub fn find(index: &Index, options: &Options) -> Result<Vec<CloneClass>> {
    let parsers = Parsers::new();
    let mut files: Vec<(PathBuf, Language, String)> = Vec::new();

    for (path, info) in index.files() {
        if !options.languages.is_empty() && !options.languages.contains(&info.language) {
            continue;
        }
        if !options.paths.is_empty() && !options.paths.iter().any(|p| path.starts_with(p)) {
            continue;
        }
        let Ok(source) = crate::vfs::read_to_string(path) else {
            continue;
        };
        files.push((path.to_path_buf(), info.language, source));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut found = Found::default();
    let mut trees = Vec::new();
    for (i, (_, language, source)) in files.iter().enumerate() {
        let parsed = parsers.parse(*language, source).ok();
        if let Some(parsed) = &parsed {
            let floor = options.floor_for(*language);
            found.sequences = language.class() == crate::lang::LanguageClass::Imperative;
            collect(parsed.root(), source, i, options, floor, &mut found);
        }
        trees.push(parsed);
    }
    let mut candidates = found.candidates;
    candidates.extend(runs::candidates(&found.runs));

    // Group by hash.
    let mut by_hash: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, candidate) in candidates.iter().enumerate() {
        by_hash.entry(candidate.hash).or_default().push(i);
    }

    let mut groups: Vec<Vec<usize>> = by_hash
        .into_values()
        .filter(|members| members.len() > 1)
        .collect();
    // Biggest first, and by position within a size so the output is stable.
    groups.sort_by_key(|members| {
        let first = &candidates[members[0]];
        (
            std::cmp::Reverse(first.tokens),
            first.depth,
            first.file_index,
            first.span.start,
        )
    });

    // Only maximal clones.
    let mut known = relation::Known::new();
    let mut covered: Vec<Vec<Span>> = vec![Vec::new(); files.len()];
    let mut classes = Vec::new();

    for members in groups {
        let mut instances = Vec::new();
        let mut claimed: Vec<(usize, Span)> = Vec::new();
        for &m in &members {
            let candidate = &candidates[m];
            let inside_a_reported_clone = covered[candidate.file_index]
                .iter()
                .any(|s| s.start <= candidate.span.start && candidate.span.end <= s.end);
            if inside_a_reported_clone {
                continue;
            }
            // Two instances of one class must not be the same bytes twice.
            if claimed
                .iter()
                .any(|(f, s)| *f == candidate.file_index && overlaps(*s, candidate.span))
            {
                continue;
            }
            claimed.push((candidate.file_index, candidate.span));
            instances.push(m);
        }
        if instances.len() < 2 {
            continue;
        }

        let first = &candidates[instances[0]];
        let (relation, apart) = related(index, &files, &trees, &candidates, &instances, &mut known);
        let mut class = CloneClass {
            language: files[first.file_index].1,
            tokens: first.tokens,
            relation,
            apart,
            instances: Vec::new(),
        };
        for m in instances {
            let candidate = &candidates[m];
            let (path, _, source) = &files[candidate.file_index];
            covered[candidate.file_index].push(candidate.span);
            let lines = LineIndex::new(source);
            let from = lines.line_col(candidate.span.start, source);
            // The end is exclusive, so the last covered byte is one before it.
            let to = lines.line_col(candidate.span.end.saturating_sub(1), source);
            class.instances.push(Clone {
                file: path.clone(),
                span: candidate.span,
                start_line: from.line,
                end_line: to.line,
                start_col: from.col,
                end_col: to.col + 1,
                name: relation::own(index, path, candidate.span).map(|own| own.name.clone()),
            });
        }
        class.instances.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then_with(|| a.span.start.cmp(&b.span.start))
        });
        classes.push(class);
    }

    classes.sort_by_key(|c| {
        (
            std::cmp::Reverse(c.redundant_tokens()),
            c.instances[0].file.clone(),
            c.instances[0].span.start,
        )
    });
    Ok(classes)
}

#[derive(Default)]
struct Found {
    candidates: Vec<Candidate>,
    runs: Vec<runs::Run>,
    sequences: bool,
}

fn related(
    index: &Index,
    files: &[(PathBuf, Language, String)],
    trees: &[Option<crate::parse::Parsed>],
    candidates: &[Candidate],
    instances: &[usize],
    known: &mut relation::Known,
) -> (Relation, Vec<String>) {
    let place = |at: &usize| {
        let candidate = &candidates[*at];
        let (file, _, source) = &files[candidate.file_index];
        let root = trees[candidate.file_index].as_ref()?.root();
        Some(relation::Place {
            file,
            source,
            root,
            span: candidate.span,
            own: relation::own(index, file, candidate.span).map(|own| own.id),
        })
    };
    let places: Option<Vec<relation::Place<'_>>> = instances.iter().map(place).collect();
    let Some((first, others)) = places.as_deref().and_then(|places| places.split_first()) else {
        return (Relation::Shape, Vec::new());
    };
    let mut relation = Relation::Identical;
    for other in others {
        relation = relation.max(relation::between(index, known, first, other));
    }
    let mut apart = Vec::new();
    if relation != Relation::Shape {
        for other in others {
            apart.extend(relation::apart(index, known, first, other));
        }
    }
    apart.sort();
    apart.dedup();
    (relation, apart)
}

fn overlaps(a: Span, b: Span) -> bool {
    a.start < b.end && b.start < a.end
}

/// Hash every subtree large enough to be worth comparing.
fn collect(
    root: Node<'_>,
    source: &str,
    file_index: usize,
    options: &Options,
    floor: usize,
    found: &mut Found,
) {
    // (node, depth, whether its children have been processed)
    let mut stack: Vec<(Node<'_>, usize, bool)> = vec![(root, 0, false)];
    let mut hashes: HashMap<usize, (u64, usize)> = HashMap::new();

    while let Some((node, depth, expanded)) = stack.pop() {
        if !expanded {
            stack.push((node, depth, true));
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                stack.push((child, depth + 1, false));
            }
            continue;
        }

        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();

        let (hash, tokens) = if children.is_empty() {
            // A leaf is one token.
            let mut h = fnv(node.kind().as_bytes());
            if options.exact {
                h = mix(h, fnv(Span::from(node).text(source).as_bytes()));
            }
            (h, 1)
        } else {
            let mut h = fnv(node.kind().as_bytes());
            let mut tokens = 0usize;
            for child in &children {
                let (child_hash, child_tokens) = hashes
                    .get(&child.id())
                    .copied()
                    .unwrap_or_else(|| (fnv(child.kind().as_bytes()), 1));
                h = mix(h, child_hash);
                tokens += child_tokens;
            }
            (h, tokens)
        };
        hashes.insert(node.id(), (hash, tokens));

        let stated = |child: &&Node| child.is_named() && runs::is_statement(child.kind());
        if found.sequences && tokens >= floor && children.iter().filter(stated).count() > 1 {
            let items = children.iter().map(|child| {
                let (hash, tokens) = hashes[&child.id()];
                runs::Item {
                    hash,
                    tokens,
                    span: Span::from(*child),
                    statement: stated(&child),
                }
            });
            found.runs.push(runs::Run {
                file_index,
                depth,
                floor,
                items: items.collect(),
            });
        }

        if tokens >= floor && node.is_named() {
            found.candidates.push(Candidate {
                hash,
                file_index,
                span: Span::from(node),
                tokens,
                depth,
            });
        }
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

/// Order-dependent combination, so `f(a, b)` and `f(b, a)` differ.
fn mix(accumulated: u64, next: u64) -> u64 {
    let mut h = accumulated ^ next.wrapping_add(0x9e37_79b9_7f4a_7c15);
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h
}

/// Is duplicate detection meaningful for this language?
pub fn unparsed(index: &Index, options: &Options) -> Vec<PathBuf> {
    index
        .files()
        .filter(|(path, info)| {
            info.gaps.contains(&FactGap::SyntaxErrors)
                && (options.languages.is_empty() || options.languages.contains(&info.language))
                && (options.paths.is_empty() || options.paths.iter().any(|p| path.starts_with(p)))
        })
        .map(|(path, _)| path.to_path_buf())
        .collect()
}

/// Convenience for callers that only have a path prefix and defaults.
pub fn find_in(index: &Index, root: &Path) -> Result<Vec<CloneClass>> {
    crate::capabilities::record_workspace(crate::capabilities::Capability::Duplicates, index);
    find(
        index,
        &Options {
            paths: vec![root.to_path_buf()],
            ..Options::default()
        },
    )
}
