use crate::index::Index;
use crate::model::{Symbol, SymbolId};
use crate::span::Span;
use std::collections::HashMap;
use std::path::Path;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    Identical,
    Renamed,
    Shape,
}

impl Relation {
    pub fn described(self) -> &'static str {
        match self {
            Relation::Identical => "These copies are identical.",
            Relation::Renamed => {
                "These copies differ only in their own names and names each keeps to itself."
            }
            Relation::Shape => "These copies share a shape; names or values differ.",
        }
    }
}

pub(super) struct Place<'a> {
    pub file: &'a Path,
    pub source: &'a str,
    pub root: Node<'a>,
    pub span: Span,
    pub own: Option<SymbolId>,
}

pub(super) fn own<'i>(index: &'i Index, file: &Path, span: Span) -> Option<&'i Symbol> {
    let symbols = index.file(file)?.symbols.iter();
    let mut declared = symbols.filter_map(|id| index.symbol(*id));
    declared.find(|symbol| symbol.full_span == span)
}

#[derive(PartialEq, Eq, Hash, Clone)]
enum Bound {
    Within(SymbolId),
    Outside(String),
}

fn leaves(copy: &Place<'_>) -> Vec<Span> {
    let mut found = Vec::new();
    let mut pending = vec![copy.root];
    while let Some(node) = pending.pop() {
        let span = Span::from(node);
        if span.end <= copy.span.start || copy.span.end <= span.start {
            continue;
        }
        if node.child_count() == 0 {
            if copy.span.contains(span) && !span.is_empty() {
                found.push(span);
            }
            continue;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor));
    }
    found.sort_by_key(|span| span.start);
    found
}

fn entity(index: &Index, id: SymbolId) -> SymbolId {
    index.definition_group(id).into_iter().min().unwrap_or(id)
}

#[derive(Default)]
pub(super) struct Names {
    declared: HashMap<(usize, usize), SymbolId>,
    read: HashMap<(usize, usize), SymbolId>,
}

pub(super) type Known = HashMap<std::path::PathBuf, Names>;

fn names<'k>(index: &Index, known: &'k mut Known, file: &Path) -> &'k Names {
    known.entry(file.to_path_buf()).or_insert_with(|| {
        let mut names = Names::default();
        let info = index.file(file);
        let symbols = info.into_iter().flat_map(|info| info.symbols.iter());
        for symbol in symbols.filter_map(|id| index.symbol(*id)) {
            let at = (symbol.name_span.start, symbol.name_span.end);
            names.declared.entry(at).or_insert(symbol.id);
        }
        for reference in index.references_in(file) {
            if let Some(target) = reference.target {
                let at = (reference.span.start, reference.span.end);
                names.read.entry(at).or_insert(target);
            }
        }
        names
    })
}

fn bound(index: &Index, known: &mut Known, copy: &Place<'_>, leaf: Span) -> Bound {
    let names = names(index, known, copy.file);
    let at = (leaf.start, leaf.end);
    if let Some(id) = names.declared.get(&at) {
        return Bound::Within(entity(index, *id));
    }
    let target = names.read.get(&at).and_then(|id| index.symbol(*id));
    match target {
        Some(symbol) if symbol.file == copy.file && copy.span.contains(symbol.name_span) => {
            Bound::Within(entity(index, symbol.id))
        }
        _ => Bound::Outside(leaf.text(copy.source).to_string()),
    }
}

fn leaves_its_copy(index: &Index, copy: &Place<'_>, id: SymbolId) -> bool {
    let inside = |file: &Path, span: Span| file == copy.file && copy.span.contains(span);
    let group = index.definition_group(id);
    let declared = group.iter().filter_map(|member| index.symbol(*member));
    let mut declared = declared.chain(index.symbol(id));
    let seen = declared.any(|symbol| symbol.exported || !inside(&symbol.file, symbol.name_span));
    let read = index.references_to(id);
    seen || read
        .iter()
        .any(|reference| !inside(&reference.file, reference.span))
}

pub(super) fn between(
    index: &Index,
    known: &mut Known,
    first: &Place<'_>,
    other: &Place<'_>,
) -> Relation {
    let (ours, theirs) = (leaves(first), leaves(other));
    if ours.len() != theirs.len() {
        return Relation::Shape;
    }
    let text = |copy: &Place<'_>, leaf: &Span| leaf.text(copy.source).to_string();
    let pairs = || ours.iter().zip(&theirs);
    if pairs().all(|(a, b)| text(first, a) == text(other, b)) {
        return Relation::Identical;
    }
    let mut forward: HashMap<Bound, Bound> = HashMap::new();
    let mut backward: HashMap<Bound, Bound> = HashMap::new();
    let called = |place: &Place<'_>| place.own.map(|id| Bound::Within(entity(index, id)));
    let (ours_called, theirs_called) = (called(first), called(other));
    for (a, b) in pairs() {
        let from = bound(index, known, first, *a);
        let to = bound(index, known, other, *b);
        let renamed = text(first, a) != text(other, b);
        match (&from, &to) {
            (Bound::Within(_), Bound::Within(kept)) => {
                let own =
                    ours_called.as_ref() == Some(&from) && theirs_called.as_ref() == Some(&to);
                if renamed && !own && leaves_its_copy(index, other, *kept) {
                    eprintln!(
                        "DIAG leaves {:?} {:?} refs {:?}",
                        text(other, b),
                        index.symbol(*kept),
                        index
                            .references_to(*kept)
                            .iter()
                            .map(|r| r.span)
                            .collect::<Vec<_>>()
                    );
                    return Relation::Shape;
                }
            }
            (Bound::Outside(_), Bound::Outside(_)) if !renamed => {}
            _ => {
                eprintln!(
                    "DIAG mismatch {:?} {:?} {:?} {:?}",
                    text(first, a),
                    text(other, b),
                    matches!(from, Bound::Within(_)),
                    matches!(to, Bound::Within(_))
                );
                return Relation::Shape;
            }
        }
        let agreed = forward.entry(from.clone()).or_insert_with(|| to.clone()) == &to;
        if !agreed {
            eprintln!("DIAG forward {:?} {:?}", text(first, a), text(other, b));
        }
        if !agreed || backward.entry(to).or_insert_with(|| from.clone()) != &from {
            eprintln!("DIAG bijection {:?} {:?}", text(first, a), text(other, b));
            return Relation::Shape;
        }
    }
    Relation::Renamed
}
