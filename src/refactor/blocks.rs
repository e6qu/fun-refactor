//! Moving the statements of one block to another place.

use super::is_function_definition;
use crate::parse::Parsed;
use crate::span::Span;
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(crate) fn named<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.kind().contains("comment"))
        .collect()
}

pub(crate) fn every<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        let mut cursor = current.walk();
        stack.extend(current.children(&mut cursor));
        found.push(current);
    }
    found
}

pub(crate) fn is_name(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "shorthand_field_identifier"
    )
}

pub(crate) fn names_in(node: Node<'_>, source: &str) -> BTreeSet<String> {
    every(node)
        .into_iter()
        .filter(|node| is_name(node.kind()))
        .map(|node| Span::from(node).text(source).to_owned())
        .collect()
}

pub(crate) fn function_around(node: Node<'_>) -> Option<Node<'_>> {
    let mut current = node.parent();
    while let Some(candidate) = current {
        let kind = candidate.kind();
        if is_function_definition(kind)
            || matches!(kind, "lambda" | "closure_expression" | "lambda_expression")
        {
            return Some(candidate);
        }
        current = candidate.parent();
    }
    None
}

fn declared_by(statement: Node<'_>, source: &str) -> BTreeSet<String> {
    let bound = ["pattern", "name", "left"]
        .iter()
        .find_map(|field| statement.child_by_field_name(field));
    if let Some(bound) = bound {
        return names_in(bound, source);
    }
    let parts: Vec<Node<'_>> = named(statement)
        .into_iter()
        .filter(|child| child.kind().contains("declarator") || child.kind().contains("_spec"))
        .collect();
    if !parts.is_empty() {
        return parts
            .into_iter()
            .flat_map(|part| declared_by(part, source))
            .collect();
    }
    named(statement)
        .into_iter()
        .find(|child| is_name(child.kind()))
        .map(|child| Span::from(child).text(source).to_owned())
        .into_iter()
        .collect()
}

/// The names this block declares for itself, nested blocks left out.
pub(crate) fn declared_in(block: Node<'_>, source: &str) -> BTreeSet<String> {
    named(block)
        .into_iter()
        .flat_map(|statement| match statement.kind() {
            "statement_list" => declared_in(statement, source),
            kind if kind.contains("declaration") || kind.ends_with("_item") => {
                declared_by(statement, source)
            }
            _ => BTreeSet::new(),
        })
        .collect()
}

/// A name this block declares that the code around `without` also uses.
pub(crate) fn clashes(block: Node<'_>, without: Span, source: &str) -> Option<String> {
    let declared = declared_in(block, source);
    if declared.is_empty() {
        return None;
    }
    let mut scope = block;
    while let Some(parent) = scope.parent() {
        scope = parent;
    }
    every(function_around(block).unwrap_or(scope))
        .into_iter()
        .filter(|node| is_name(node.kind()) && !without.contains(Span::from(*node)))
        .map(|node| Span::from(node).text(source).to_owned())
        .find(|name| declared.contains(name))
}

/// Multi-line text whose leading spaces are part of its value.
fn is_exact_text(kind: &str) -> bool {
    matches!(
        kind,
        "string"
            | "template_string"
            | "string_literal"
            | "raw_string_literal"
            | "raw_string"
            | "heredoc_redirect"
    )
}

/// The lines of `region`, with the shallowest one at `indent` and exact text left alone.
pub(crate) fn reindent(parsed: &Parsed, source: &str, region: Span, indent: &str) -> String {
    let line_start = source[..region.start].rfind('\n').map_or(0, |at| at + 1);
    let start = if source[line_start..region.start].trim().is_empty() {
        line_start
    } else {
        region.start
    };
    let region = Span::new(start, region.end);
    let exact: Vec<Span> = every(parsed.root())
        .into_iter()
        .filter(|node| is_exact_text(node.kind()))
        .map(Span::from)
        .collect();
    let mut at = region.start;
    let mut lines: Vec<(bool, &str)> = Vec::new();
    for line in region.text(source).split('\n') {
        let keep = exact.iter().any(|span| span.start < at && at < span.end);
        lines.push((keep, line));
        at += line.len() + 1;
    }
    let blank = |line: &(bool, &str)| !line.0 && line.1.trim().is_empty();
    while lines.first().is_some_and(blank) {
        lines.remove(0);
    }
    while lines.last().is_some_and(blank) {
        lines.pop();
    }
    let depth = |line: &str| line.len() - line.trim_start().len();
    let common = lines
        .iter()
        .filter(|line| !line.0 && !line.1.trim().is_empty())
        .map(|line| depth(line.1))
        .min()
        .unwrap_or(0);
    let text = lines
        .iter()
        .map(|(keep, line)| {
            if *keep {
                (*line).to_owned()
            } else if line.trim().is_empty() {
                String::new()
            } else {
                format!("{indent}{}", &line[common..])
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    text.trim_start().to_owned()
}
