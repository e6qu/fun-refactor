use crate::index::Index;
use crate::lang::Language;
use crate::model::{ReferenceKind, Symbol, SymbolKind};
use crate::parse::Parsed;
use crate::span::Span;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

#[derive(Default)]
pub struct Sites {
    pub edits: Vec<(PathBuf, Span)>,
    pub left: Vec<(PathBuf, usize, String)>,
}

fn read(file: &Path) -> Option<(String, Parsed)> {
    let source = crate::vfs::read_to_string(file).ok()?;
    let language = crate::lang::detect(file)?;
    let parsed = crate::parse::Parsers::new().parse(language, &source).ok()?;
    Some((source, parsed))
}

fn descendants(node: Node<'_>) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        out.push(current);
        let mut cursor = current.walk();
        stack.extend(current.children(&mut cursor));
    }
    out
}

fn span(node: Node<'_>) -> Span {
    Span::new(node.start_byte(), node.end_byte())
}

fn inside_quotes(node: Node<'_>, source: &str) -> Span {
    let mut cursor = node.walk();
    let content: Vec<Node<'_>> = node
        .children(&mut cursor)
        .filter(|child| child.kind() == "string_content")
        .collect();
    if let (Some(first), Some(last)) = (content.first(), content.last()) {
        return Span::new(first.start_byte(), last.end_byte());
    }
    let text = &source[node.start_byte()..node.end_byte()];
    let open = text.find('"').map_or(0, |at| at + 1);
    let close = text.rfind('"').filter(|at| *at >= open).unwrap_or(open);
    Span::new(node.start_byte() + open, node.start_byte() + close)
}

pub fn python_exports(symbol: &Symbol) -> Vec<(PathBuf, Span)> {
    if symbol.language != Language::Python || symbol.container.is_some() {
        return Vec::new();
    }
    let Some((source, parsed)) = read(&symbol.file) else {
        return Vec::new();
    };
    let root = parsed.root();
    let mut cursor = root.walk();
    let mut found = Vec::new();
    for statement in root.children(&mut cursor) {
        let Some(assignment) = statement.named_child(0) else {
            continue;
        };
        if !matches!(assignment.kind(), "assignment" | "augmented_assignment") {
            continue;
        }
        let names_all = assignment
            .child_by_field_name("left")
            .is_some_and(|left| &source[left.start_byte()..left.end_byte()] == "__all__");
        let Some(list) = assignment.child_by_field_name("right") else {
            continue;
        };
        if !names_all || !matches!(list.kind(), "list" | "tuple") {
            continue;
        }
        let mut entries = list.walk();
        for entry in list.named_children(&mut entries) {
            let inside = inside_quotes(entry, &source);
            if entry.kind() == "string" && source[inside.start..inside.end] == symbol.name {
                found.push((symbol.file.clone(), inside));
            }
        }
    }
    found
}

pub fn python_keywords(index: &Index, symbol: &Symbol) -> Sites {
    let mut sites = Sites::default();
    if symbol.language != Language::Python || symbol.kind != SymbolKind::Parameter {
        return sites;
    }
    let Some(function) = symbol.container.and_then(|id| index.symbol(id)) else {
        return sites;
    };
    let mut callables = vec![function];
    if function.name == "__init__" {
        callables.extend(function.container.and_then(|id| index.symbol(id)));
    }
    let mut seen = std::collections::HashSet::new();
    for callable in callables {
        let resolved = index.references_to(callable.id).into_iter();
        let by_name = index.unresolved_matching(callable.id).into_iter();
        for reference in resolved.chain(by_name) {
            if !seen.insert((reference.file.clone(), reference.span)) {
                continue;
            }
            let settled = reference.target.is_some_and(|target| {
                index.definition_group(callable.id).contains(&target)
                    && reference.confidence.is_safe_to_rewrite()
            });
            let elsewhere =
                reference.target.is_some() && reference.confidence.is_safe_to_rewrite() && !settled;
            if elsewhere || !matches!(reference.kind, ReferenceKind::Call | ReferenceKind::Field) {
                continue;
            }
            let Some((source, parsed)) = read(&reference.file) else {
                continue;
            };
            let Some(keyword) = keyword_of_call(&parsed, &source, reference.span, &symbol.name)
            else {
                continue;
            };
            match settled {
                true => sites.edits.push((reference.file.clone(), keyword)),
                false => sites.left.push((
                    reference.file.clone(),
                    keyword.start,
                    format!(
                        "`{}=` left unchanged: nothing settles that this call reaches `{}`",
                        symbol.name, callable.name
                    ),
                )),
            }
        }
    }
    sites
}

fn keyword_of_call(parsed: &Parsed, source: &str, callee: Span, name: &str) -> Option<Span> {
    let mut node = parsed.descendant_at(callee.start, callee.end)?;
    let call = loop {
        let parent = node.parent()?;
        let function = parent.child_by_field_name("function");
        if parent.kind() == "call" && function.is_some_and(|f| f.end_byte() == callee.end) {
            break parent;
        }
        if parent.start_byte() < callee.start && parent.kind() != "attribute" {
            return None;
        }
        node = parent;
    };
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let found = arguments
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() == "keyword_argument")
        .filter_map(|argument| argument.child_by_field_name("name"))
        .find(|written| &source[written.start_byte()..written.end_byte()] == name);
    found.map(span)
}

const FORMATS_FIRST: &[&str] = &[
    "print",
    "println",
    "eprint",
    "eprintln",
    "format",
    "format_args",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
    "anyhow",
    "bail",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
];
const FORMATS_SECOND: &[&str] = &["write", "writeln", "assert", "debug_assert", "ensure"];
const FORMATS_THIRD: &[&str] = &[
    "assert_eq",
    "assert_ne",
    "debug_assert_eq",
    "debug_assert_ne",
];

fn format_strings<'t>(root: Node<'t>, source: &str) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    for invocation in descendants(root) {
        if invocation.kind() != "macro_invocation" {
            continue;
        }
        let Some(written) = invocation.child_by_field_name("macro") else {
            continue;
        };
        let path = &source[written.start_byte()..written.end_byte()];
        let name = path.rsplit("::").next().unwrap_or(path);
        let position = match name {
            name if FORMATS_FIRST.contains(&name) => 0,
            name if FORMATS_SECOND.contains(&name) => 1,
            name if FORMATS_THIRD.contains(&name) => 2,
            _ => continue,
        };
        let mut cursor = invocation.walk();
        let Some(tokens) = invocation
            .children(&mut cursor)
            .find(|child| child.kind() == "token_tree")
        else {
            continue;
        };
        let mut argument = 0;
        let mut cursor = tokens.walk();
        for token in tokens.children(&mut cursor) {
            match token.kind() {
                "," => argument += 1,
                "string_literal" | "raw_string_literal" if argument == position => {
                    found.push(token);
                    break;
                }
                _ => {}
            }
        }
    }
    found
}

fn captures(text: &str, name: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let word = |at: usize| {
        let ends = at + name.len();
        text[at..].starts_with(name)
            && !bytes
                .get(ends)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    };
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'{' {
            at += 1;
            continue;
        }
        if bytes.get(at + 1) == Some(&b'{') {
            at += 2;
            continue;
        }
        let close = text[at..].find('}').map_or(bytes.len(), |n| at + n);
        let hole = &text[at + 1..close];
        let colon = hole.find(':').unwrap_or(hole.len());
        if hole[..colon].trim() == name {
            found.push(at + 1 + hole.find(name).unwrap_or(0));
        }
        let mut inside = colon;
        while let Some(next) = hole[inside..].find(name) {
            let here = at + 1 + inside + next;
            let before = bytes[here - 1];
            let own_word = !(before.is_ascii_alphanumeric() || before == b'_');
            if own_word && word(here) && bytes.get(here + name.len()) == Some(&b'$') {
                found.push(here);
            }
            inside += next + name.len();
        }
        at = close + 1;
    }
    found
}

pub fn rust_captures(index: &Index, symbol: &Symbol) -> Vec<(PathBuf, Span)> {
    let binds = matches!(
        symbol.kind,
        SymbolKind::Variable | SymbolKind::Parameter | SymbolKind::Constant
    );
    if symbol.language != Language::Rust || !binds {
        return Vec::new();
    }
    let Some(info) = index.file(&symbol.file) else {
        return Vec::new();
    };
    let Some((source, parsed)) = read(&symbol.file) else {
        return Vec::new();
    };
    let scope = |id| info.scopes.iter().find(|scope| scope.id == id);
    let depth = |id| {
        let mut depth = 0;
        let mut at = scope(id).and_then(|scope| scope.parent);
        while let Some(parent) = at {
            depth += 1;
            at = scope(parent).and_then(|scope| scope.parent);
        }
        depth
    };
    let rivals: Vec<&Symbol> = index
        .find_symbols(&symbol.name, Some(&symbol.file))
        .into_iter()
        .filter(|other| {
            matches!(
                other.kind,
                SymbolKind::Variable | SymbolKind::Parameter | SymbolKind::Constant
            )
        })
        .collect();
    let winner = |offset: usize| {
        rivals
            .iter()
            .filter(|other| {
                let visible = scope(other.scope).is_some_and(|s| s.span.contains_offset(offset));
                let declared = other.kind != SymbolKind::Variable || other.name_span.end <= offset;
                visible && declared
            })
            .max_by_key(|other| (depth(other.scope), other.name_span.start))
            .map(|other| other.id)
    };
    let mut found = Vec::new();
    for literal in format_strings(parsed.root(), &source) {
        let inside = inside_quotes(literal, &source);
        for at in captures(&source[inside.start..inside.end], &symbol.name) {
            let start = inside.start + at;
            if winner(start) == Some(symbol.id) {
                found.push((
                    symbol.file.clone(),
                    Span::new(start, start + symbol.name.len()),
                ));
            }
        }
    }
    found
}

pub fn declared_in_shorthand_pattern(symbol: &Symbol) -> bool {
    const PATTERNS: &[&str] = &[
        "shorthand_property_identifier_pattern",
        "shorthand_field_identifier",
    ];
    let Some((_, parsed)) = read(&symbol.file) else {
        return false;
    };
    parsed
        .descendant_at(symbol.name_span.start, symbol.name_span.end)
        .is_some_and(|node| {
            PATTERNS.contains(&node.kind())
                || node
                    .parent()
                    .is_some_and(|parent| PATTERNS.contains(&parent.kind()))
        })
}

pub fn go_hides_a_reader(index: &Index, symbol: &Symbol, new_name: &str) -> Option<String> {
    let upper = |name: &str| name.chars().next().is_some_and(char::is_uppercase);
    if symbol.language != Language::Go || !upper(&symbol.name) || upper(new_name) {
        return None;
    }
    let home = symbol.file.parent();
    let reader = index
        .references_to(symbol.id)
        .into_iter()
        .find(|reference| reference.file.parent() != home)?;
    Some(format!(
        "`{new_name}` starts with a lower-case letter, so only its own package could read \
         it, and {} reads `{}` from another package.",
        reader.file.display(),
        symbol.name
    ))
}
