//! Value flow: where does this value come from, and where does it go.

use crate::index::Index;
use crate::lang::{Language, LanguageClass};
use crate::model::{Confidence, ReferenceKind, SymbolId, SymbolKind};
use crate::parse::Parsers;
use crate::span::Span;
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

mod shared;

/// Which way to follow the flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowDirection {
    /// Where did this value come from?
    Backward,
    /// Where does this value end up?
    Forward,
}

/// Why a flow chain stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    /// Reached a literal or a parameter, the origin.
    Origin(String),
    /// The value passes through a call whose target did not resolve.
    UnresolvedCall(String),
    /// The name did not resolve to any definition.
    Unresolved(String),
    /// Resolution was too weak to follow.
    TooWeak(Confidence),
    /// The walk hit the depth limit; more may lie beyond.
    DepthLimit,
    /// The value crosses a function boundary, which this tier does not follow.
    CrossesFunctionBoundary(String),
    WrittenByUnreadCall(String, String),
}

impl std::fmt::Display for StopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StopReason::Origin(what) => write!(f, "origin: {what}"),
            StopReason::UnresolvedCall(name) => {
                write!(
                    f,
                    "value comes from call to '{name}', which did not resolve"
                )
            }
            StopReason::Unresolved(name) => write!(f, "'{name}' did not resolve to a definition"),
            StopReason::TooWeak(c) => {
                write!(f, "resolution only '{}'; not followed", c.as_str())
            }
            StopReason::DepthLimit => write!(f, "depth limit reached; more may lie beyond"),
            StopReason::CrossesFunctionBoundary(name) => write!(
                f,
                "'{name}' crosses a function boundary; nothing here follows inter-procedural flow"
            ),
            StopReason::WrittenByUnreadCall(name, call) => write!(
                f,
                "'{name}' goes to '{call}', which may write it; that call did not resolve"
            ),
        }
    }
}

/// One hop in a flow chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowStep {
    pub symbol: Option<SymbolId>,
    /// What the source says at this point.
    pub text: String,
    pub file: PathBuf,
    pub span: Span,
    pub depth: usize,
    /// How well the reference that led here resolved.
    pub confidence: Confidence,
}

/// The result of a flow query.
#[derive(Debug, Clone)]
pub struct FlowResult {
    pub direction: FlowDirection,
    pub steps: Vec<FlowStep>,
    /// Every boundary the walk refused to cross, so gaps are visible.
    pub stops: Vec<(usize, StopReason)>,
}

impl FlowResult {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The weakest link in the chain, which is the confidence of the whole answer.
    pub fn weakest_confidence(&self) -> Option<Confidence> {
        self.steps.iter().map(|s| s.confidence).max()
    }

    pub fn format_tree(&self) -> String {
        self.format_tree_under(Path::new(""))
    }

    /// [`Self::format_tree`], with each path under `root` spelled relative to it.
    pub fn format_tree_under(&self, root: &Path) -> String {
        let mut out = String::new();
        for step in &self.steps {
            let marker = if step.confidence.is_safe_to_rewrite() {
                String::new()
            } else {
                format!(" [{}]", step.confidence.as_str())
            };
            out.push_str(&format!(
                "{}{}  ({}){}\n",
                "  ".repeat(step.depth),
                step.text.trim(),
                step.file.strip_prefix(root).unwrap_or(&step.file).display(),
                marker
            ));
        }
        if !self.stops.is_empty() {
            out.push_str("\nStopped at:\n");
            for (depth, reason) in &self.stops {
                out.push_str(&format!("{}- {reason}\n", "  ".repeat(*depth)));
            }
        }
        out
    }
}

/// Trace where the value at `offset` comes from.
pub fn backward(index: &Index, file: &Path, offset: usize, max_depth: usize) -> Result<FlowResult> {
    if let Some(info) = index.file(file) {
        crate::capabilities::record(crate::capabilities::Capability::Flow, info.language);
        refuse_unless_it_executes(info.language)?;
    }
    let mut result = FlowResult {
        direction: FlowDirection::Backward,
        steps: Vec::new(),
        stops: Vec::new(),
    };
    let mut seen = HashSet::new();
    walk_backward(index, file, offset, 0, max_depth, &mut result, &mut seen)?;
    Ok(result)
}

fn walk_backward(
    index: &Index,
    file: &Path,
    offset: usize,
    depth: usize,
    max_depth: usize,
    result: &mut FlowResult,
    seen: &mut HashSet<(PathBuf, usize)>,
) -> Result<()> {
    if depth > max_depth {
        result.stops.push((depth, StopReason::DepthLimit));
        return Ok(());
    }
    if !seen.insert((file.to_path_buf(), offset)) {
        return Ok(());
    }

    let Some(info) = index.file(file) else {
        return Ok(());
    };
    let source = crate::vfs::read_to_string(file)?;
    let parsed = Parsers::new().parse(info.language, &source)?;

    // Find the definition this position refers to.
    let Some(symbol) = index.definition_at(file, offset) else {
        let name = index
            .reference_at(file, offset)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "<unknown>".into());
        result.stops.push((depth, StopReason::Unresolved(name)));
        return Ok(());
    };

    result.steps.push(FlowStep {
        symbol: Some(symbol.id),
        text: line_text(&source, symbol.name_span.start),
        file: symbol.file.clone(),
        span: symbol.name_span,
        depth,
        confidence: Confidence::Exact,
    });

    // A parameter's value comes from the caller, an inter-procedural step this
    // tier deliberately does not take.
    if symbol.kind == crate::model::SymbolKind::Parameter {
        result.stops.push((
            depth,
            StopReason::CrossesFunctionBoundary(symbol.name.clone()),
        ));
        let default =
            value_of_definition(&parsed, symbol.full_span, symbol.name_span).map(Span::from);
        let named: Vec<usize> = info
            .references
            .iter()
            .map(|i| &index.references[*i])
            .filter(|r| default.is_some_and(|value| value.contains(r.span)))
            .filter_map(|r| r.target.and_then(|t| index.symbol(t)))
            .filter(|origin| origin.file == symbol.file)
            .map(|origin| origin.name_span.start)
            .collect();
        for offset in named {
            walk_backward(index, file, offset, depth + 1, max_depth, result, seen)?;
        }
        return Ok(());
    }

    let mut written = later_writes(index, &parsed, symbol.id, file);
    let through = shared::writes_through_calls(index, &parsed, info, &source, symbol);
    written.extend(through.values);
    for call in through.unread {
        let reason = StopReason::WrittenByUnreadCall(symbol.name.clone(), call);
        result.stops.push((depth + 1, reason));
    }
    let value_node = value_of_definition(&parsed, symbol.full_span, symbol.name_span);
    if value_node.is_none() && written.is_empty() {
        result.stops.push((
            depth,
            StopReason::Origin(format!("{} has no initialiser", symbol.name)),
        ));
        return Ok(());
    }
    let value_span = value_node.map(Span::from);
    written.extend(value_span);

    // Identifiers inside those values are the sources to follow next.
    let contributors: Vec<_> = info
        .references
        .iter()
        .map(|i| &index.references[*i])
        .filter(|r| written.iter().any(|value| value.contains(r.span)))
        .collect();

    if contributors.is_empty() {
        let value = value_span
            .or(written.first().copied())
            .unwrap_or(symbol.name_span);
        result.stops.push((
            depth,
            StopReason::Origin(format!("literal value {}", value.text(&source).trim())),
        ));
        return Ok(());
    }

    for reference in contributors {
        if reference.kind == ReferenceKind::Call {
            match reference.target {
                Some(target) if reference.confidence.is_safe_to_rewrite() => {
                    if let Some(callee) = index.symbol(target) {
                        result.steps.push(FlowStep {
                            symbol: Some(target),
                            text: format!("returned by {}", callee.qualified_name()),
                            file: callee.file.clone(),
                            span: callee.name_span,
                            depth: depth + 1,
                            confidence: reference.confidence,
                        });
                        let returned = returned_sources(index, callee);
                        if returned.is_empty() {
                            result.stops.push((
                                depth + 1,
                                StopReason::CrossesFunctionBoundary(callee.name.clone()),
                            ));
                        }
                        for (next_file, next_offset) in returned {
                            walk_backward(
                                index,
                                &next_file,
                                next_offset,
                                depth + 2,
                                max_depth,
                                result,
                                seen,
                            )?;
                        }
                    }
                }
                _ => result.stops.push((
                    depth + 1,
                    StopReason::UnresolvedCall(reference.name.clone()),
                )),
            }
            continue;
        }

        if !reference.confidence.is_safe_to_rewrite() {
            result
                .stops
                .push((depth + 1, StopReason::TooWeak(reference.confidence)));
            continue;
        }

        match reference.target.and_then(|t| index.symbol(t)) {
            Some(source_symbol) => {
                let next_file = source_symbol.file.clone();
                let next_offset = source_symbol.name_span.start;
                walk_backward(
                    index,
                    &next_file,
                    next_offset,
                    depth + 1,
                    max_depth,
                    result,
                    seen,
                )?;
            }
            None => result
                .stops
                .push((depth + 1, StopReason::Unresolved(reference.name.clone()))),
        }
    }
    Ok(())
}

/// Trace where a symbol's value goes.
pub fn forward(index: &Index, symbol_id: SymbolId, max_depth: usize) -> Result<FlowResult> {
    if let Some(symbol) = index.symbol(symbol_id) {
        crate::capabilities::record(crate::capabilities::Capability::Flow, symbol.language);
        refuse_unless_it_executes(symbol.language)?;
    }
    let mut result = FlowResult {
        direction: FlowDirection::Forward,
        steps: Vec::new(),
        stops: Vec::new(),
    };
    let mut seen = HashSet::new();
    walk_forward(
        index,
        symbol_id,
        0,
        max_depth,
        &mut result,
        &mut seen,
        false,
    )?;
    Ok(result)
}

fn walk_forward(
    index: &Index,
    symbol_id: SymbolId,
    depth: usize,
    max_depth: usize,
    result: &mut FlowResult,
    seen: &mut HashSet<SymbolId>,
    // Reached because a use of the previous value initialised this one, so the report
    // already printed this binding's line as that use.
    already_shown: bool,
) -> Result<()> {
    if depth > max_depth {
        result.stops.push((depth, StopReason::DepthLimit));
        return Ok(());
    }
    if !seen.insert(symbol_id) {
        return Ok(());
    }
    let Some(symbol) = index.symbol(symbol_id) else {
        return Ok(());
    };

    if !already_shown {
        let source = crate::vfs::read_to_string(&symbol.file)?;
        result.steps.push(FlowStep {
            symbol: Some(symbol_id),
            text: line_text(&source, symbol.name_span.start),
            file: symbol.file.clone(),
            span: symbol.name_span,
            depth,
            confidence: Confidence::Exact,
        });
    }

    for reference in index.references_to(symbol_id) {
        let Ok(ref_source) = crate::vfs::read_to_string(&reference.file) else {
            continue;
        };
        result.steps.push(FlowStep {
            symbol: None,
            text: line_text(&ref_source, reference.span.start),
            file: reference.file.clone(),
            span: reference.span,
            depth: depth + 1,
            confidence: reference.confidence,
        });

        // If this use initialises another definition, the value flows onward.
        let Some(info) = index.file(&reference.file) else {
            continue;
        };
        let parsed = Parsers::new().parse(info.language, &ref_source)?;
        let mut targets =
            enclosing_assignment_targets(index, &parsed, &reference.file, reference.span);
        for holder in shared::written_by_use(index, &parsed, info, &ref_source, reference.span) {
            walk_forward(index, holder, depth + 1, max_depth, result, seen, false)?;
        }
        if let Some(unnamed) =
            unnamed_target(&parsed, reference.span).filter(|_| targets.is_empty())
        {
            let name = unnamed.text(&ref_source).trim().to_string();
            result.stops.push((depth + 1, StopReason::Unresolved(name)));
            continue;
        }
        if targets.is_empty() {
            for call in calls_of_returning_function(index, &parsed, info, reference.span) {
                let Ok(call_source) = crate::vfs::read_to_string(&call.file) else {
                    continue;
                };
                result.steps.push(FlowStep {
                    symbol: None,
                    text: line_text(&call_source, call.span.start),
                    file: call.file.clone(),
                    span: call.span,
                    depth: depth + 1,
                    confidence: call.confidence,
                });
                let Some(call_info) = index.file(&call.file) else {
                    continue;
                };
                let call_parsed = Parsers::new().parse(call_info.language, &call_source)?;
                targets.extend(enclosing_assignment_targets(
                    index,
                    &call_parsed,
                    &call.file,
                    call.span,
                ));
            }
        }
        for target in targets {
            walk_forward(index, target, depth + 1, max_depth, result, seen, true)?;
        }
    }

    // Report a weakly-resolved use of the same name; never assume it.
    for weak in index.unresolved_matching(symbol_id) {
        if weak.target.is_none() {
            result
                .stops
                .push((depth + 1, StopReason::Unresolved(weak.name.clone())));
        }
    }
    Ok(())
}

/// The value/initialiser subtree of a definition.
fn value_of_definition<'a>(
    parsed: &'a crate::parse::Parsed,
    full_span: Span,
    name_span: Span,
) -> Option<Node<'a>> {
    let node = parsed
        .root()
        .descendant_for_byte_range(full_span.start, full_span.end)?;

    for field in ["value", "right", "default_value"] {
        if let Some(value) = node.child_by_field_name(field) {
            // Guard against a "value" that is the name itself.
            if Span::from(value) != name_span {
                return Some(value);
            }
        }
    }

    // Some grammars nest the declarator one level down.
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        for field in ["value", "right", "default_value"] {
            if let Some(value) = child.child_by_field_name(field) {
                if Span::from(value) != name_span {
                    return Some(value);
                }
            }
        }
    }
    unpacked_value(node)
}

fn unpacked_value(name: Node<'_>) -> Option<Node<'_>> {
    let pattern = name.parent()?;
    let assignment = pattern.parent()?;
    let unpacks = matches!(pattern.kind(), "pattern_list" | "tuple_pattern")
        && assignment.child_by_field_name("left") == Some(pattern);
    let right = assignment
        .child_by_field_name("right")
        .filter(|_| unpacks)?;
    let count = pattern.named_child_count() as u32;
    let position = (0..count).find(|at| pattern.named_child(*at) == Some(name))?;
    let paired = matches!(right.kind(), "expression_list" | "tuple")
        && right.named_child_count() == pattern.named_child_count();
    match paired {
        true => right.named_child(position),
        false => Some(right),
    }
}

fn later_writes(
    index: &Index,
    parsed: &crate::parse::Parsed,
    symbol: SymbolId,
    file: &Path,
) -> Vec<Span> {
    let mut values = Vec::new();
    for write in index.references_to(symbol) {
        if write.file != file {
            continue;
        }
        let at = parsed
            .root()
            .descendant_for_byte_range(write.span.start, write.span.end);
        let Some(assignment) = at.and_then(|node| node.parent()) else {
            continue;
        };
        let left = assignment.child_by_field_name("left").map(Span::from);
        if left != Some(write.span) {
            continue;
        }
        values.extend(assignment.child_by_field_name("right").map(Span::from));
    }
    values
}

fn returned_sources(index: &Index, callee: &crate::model::Symbol) -> Vec<(PathBuf, usize)> {
    let Some(info) = index.file(&callee.file) else {
        return Vec::new();
    };
    let Ok(source) = crate::vfs::read_to_string(&callee.file) else {
        return Vec::new();
    };
    let Ok(parsed) = Parsers::new().parse(info.language, &source) else {
        return Vec::new();
    };
    let span = callee.full_span;
    let Some(function) = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
    else {
        return Vec::new();
    };
    let mut values = Vec::new();
    let mut pending = vec![function];
    while let Some(node) = pending.pop() {
        let nested = node != function
            && ["function", "closure", "lambda", "method"]
                .iter()
                .any(|kind| node.kind().contains(kind));
        if nested {
            continue;
        }
        if node.kind().contains("return") {
            values.extend(node.named_child(0).map(Span::from));
            continue;
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    if info.language == Language::Rust {
        let tail = function
            .child_by_field_name("body")
            .and_then(|body| body.named_child(body.named_child_count().saturating_sub(1) as u32))
            .filter(|last| {
                !last.kind().ends_with("_statement") && last.kind() != "let_declaration"
            });
        values.extend(tail.map(Span::from));
    }
    info.references
        .iter()
        .map(|i| &index.references[*i])
        .filter(|r| values.iter().any(|value| value.contains(r.span)))
        .filter(|r| r.kind != ReferenceKind::Call && r.confidence.is_safe_to_rewrite())
        .filter_map(|r| index.symbol(r.target?))
        .map(|symbol| (symbol.file.clone(), symbol.name_span.start))
        .collect()
}

fn calls_of_returning_function<'a>(
    index: &'a Index,
    parsed: &crate::parse::Parsed,
    info: &crate::index::FileInfo,
    span: Span,
) -> Vec<&'a crate::model::Reference> {
    let Some(mut node) = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
    else {
        return Vec::new();
    };
    let returned = loop {
        if node.kind().contains("return") {
            break true;
        }
        match node.parent() {
            Some(parent) => node = parent,
            None => break false,
        }
    };
    if !returned {
        return Vec::new();
    }
    let function = info
        .symbols
        .iter()
        .filter_map(|id| index.symbol(*id))
        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
        .filter(|s| s.full_span.contains(span))
        .min_by_key(|s| s.full_span.end - s.full_span.start);
    let Some(function) = function else {
        return Vec::new();
    };
    index
        .references_to(function.id)
        .into_iter()
        .filter(|r| r.kind == ReferenceKind::Call)
        .collect()
}

/// If `span` sits inside the value of an assignment, the symbols the assignment writes.
fn unnamed_target(parsed: &crate::parse::Parsed, span: Span) -> Option<Span> {
    let mut node = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)?;
    for _ in 0..16 {
        let value = ["value", "right"]
            .iter()
            .find_map(|field| node.child_by_field_name(field))
            .filter(|value| Span::from(*value).contains(span));
        let target = ["name", "left", "pattern"]
            .iter()
            .find_map(|field| node.child_by_field_name(field));
        if let (Some(_), Some(target)) = (value, target) {
            return Some(Span::from(target));
        }
        node = node.parent()?;
    }
    None
}

fn enclosing_assignment_targets(
    index: &Index,
    parsed: &crate::parse::Parsed,
    file: &Path,
    span: Span,
) -> Vec<SymbolId> {
    let Some(mut node) = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
    else {
        return Vec::new();
    };

    for _ in 0..16 {
        for field in ["value", "right"] {
            if let Some(value) = node.child_by_field_name(field) {
                if Span::from(value).contains(span) {
                    // A node can hold the value without naming anything: Rust's `cleaned as
                    // i64` is a `type_cast_expression` whose `value` is the reference.
                    let Some(target_span) = node
                        .child_by_field_name("name")
                        .or_else(|| node.child_by_field_name("left"))
                        .or_else(|| node.child_by_field_name("pattern"))
                        .map(Span::from)
                    else {
                        continue;
                    };
                    let Some(info) = index.file(file) else {
                        return Vec::new();
                    };
                    let candidates = || info.symbols.iter().filter_map(|id| index.symbol(*id));
                    // The name the grammar pointed at, wherever it names a symbol
                    // exactly.
                    if let Some(exact) = candidates().find(|s| s.name_span == target_span) {
                        return vec![exact.id];
                    }
                    let unpacked: Vec<SymbolId> = candidates()
                        .filter(|s| target_span.contains(s.name_span))
                        .map(|s| s.id)
                        .collect();
                    if !unpacked.is_empty() {
                        return unpacked;
                    }
                    let rewritten: Vec<SymbolId> = info
                        .references
                        .iter()
                        .map(|i| &index.references[*i])
                        .filter(|r| target_span.contains(r.span))
                        .filter_map(|r| r.target)
                        .collect();
                    if !rewritten.is_empty() {
                        return rewritten;
                    }
                    // Otherwise the *smallest* binding whose span holds that name.
                    return candidates()
                        .filter(|s| {
                            matches!(
                                s.kind,
                                SymbolKind::Variable
                                    | SymbolKind::Constant
                                    | SymbolKind::Parameter
                                    | SymbolKind::Field
                                    | SymbolKind::Key
                            )
                        })
                        .filter(|s| s.full_span.contains(target_span))
                        .min_by_key(|s| s.full_span.end - s.full_span.start)
                        .map(|s| s.id)
                        .into_iter()
                        .collect();
                }
            }
        }
        let Some(parent) = node.parent() else {
            break;
        };
        node = parent;
    }
    Vec::new()
}

/// The trimmed source line containing `offset`, for display.
fn line_text(source: &str, offset: usize) -> String {
    let index = crate::span::LineIndex::new(source);
    let pos = index.line_col(offset, source);
    index
        .line_span(pos.line)
        .map(|s| s.text(source).trim().to_string())
        .unwrap_or_default()
}

/// Does flow analysis apply to this language?
pub fn supports_flow(language: Language) -> bool {
    language.class() == LanguageClass::Imperative
}

/// Does flow analysis apply to this file's language?
pub fn applies_to(index: &Index, file: &Path) -> bool {
    index
        .file(file)
        .is_some_and(|info| supports_flow(info.language))
}

/// The refusal both entry points owe a language that does not execute.
fn refuse_unless_it_executes(language: Language) -> Result<()> {
    if supports_flow(language) {
        return Ok(());
    }
    let because = match crate::analysis::provenance::supports_provenance(language) {
        true => {
            "this language runs by substitution and override rather than by\
                 execution, so `fr flow` traces its provenance instead of its dataflow"
        }
        false => {
            "this language runs by substitution and override rather than by\
                  execution, and it has no substitution model to trace either: a value lands where the code uses it"
        }
    };
    Err(crate::refactor::Refusal::Unsupported {
        operation: "following dataflow".into(),
        language,
        because,
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{ScanResult, SourceFile};

    fn workspace(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
        let tmp = tempfile::tempdir().unwrap();
        let mut scanned = ScanResult::default();
        for (name, content) in files {
            let path = tmp.path().join(name);
            crate::vfs::write(&path, content).unwrap();
            scanned.files.push(SourceFile {
                language: crate::lang::detect(&path).unwrap(),
                path,
            });
        }
        (tmp, Index::build_from_scan(&scanned).unwrap())
    }

    #[test]
    fn backward_follows_an_assignment_chain() {
        let src = "fn f() {\n    let a = 1;\n    let b = a;\n    let c = b;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");

        let c_offset = src.find("let c").unwrap() + 4;
        let flow = backward(&index, &path, c_offset, 10).unwrap();

        let texts: Vec<&str> = flow.steps.iter().map(|s| s.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.contains("let c = b")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("let b = a")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("let a = 1")), "{texts:?}");
    }

    #[test]
    fn backward_reports_a_literal_origin() {
        let src = "fn f() {\n    let a = 42;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let a").unwrap() + 4, 5).unwrap();
        assert!(
            flow.stops
                .iter()
                .any(|(_, r)| matches!(r, StopReason::Origin(_))),
            "reaching a literal is an origin: {:?}",
            flow.stops
        );
    }

    #[test]
    fn backward_stops_loudly_at_a_function_boundary() {
        // A parameter's value comes from callers; this tier must say so, not guess.
        let src = "fn f(input: i32) {\n    let a = input;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let a").unwrap() + 4, 5).unwrap();
        assert!(
            flow.stops
                .iter()
                .any(|(_, r)| matches!(r, StopReason::CrossesFunctionBoundary(_))),
            "expected a boundary stop, got {:?}",
            flow.stops
        );
    }

    #[test]
    fn backward_reports_an_unresolved_call_rather_than_following_it() {
        let src = "fn f() {\n    let a = mystery_call();\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let a").unwrap() + 4, 5).unwrap();
        assert!(
            flow.stops
                .iter()
                .any(|(_, r)| matches!(r, StopReason::UnresolvedCall(_))),
            "the flow reports an unresolvable call rather than skipping it: {:?}",
            flow.stops
        );
    }

    #[test]
    fn backward_records_a_resolved_call_as_its_source() {
        let src = "fn make() -> i32 { 1 }\nfn f() {\n    let a = make();\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let a").unwrap() + 4, 5).unwrap();
        assert!(
            flow.steps
                .iter()
                .any(|s| s.text.contains("returned by make")),
            "got {:?}",
            flow.steps.iter().map(|s| &s.text).collect::<Vec<_>>()
        );
    }

    #[test]
    fn forward_finds_every_use() {
        let src = "fn f() {\n    let a = 1;\n    g(a);\n    h(a);\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let a = index
            .definition_at(&path, src.find("let a").unwrap() + 4)
            .unwrap();

        let flow = forward(&index, a.id, 5).unwrap();
        let uses = flow.steps.iter().filter(|s| s.text.contains("(a)")).count();
        assert_eq!(uses, 2, "both uses should appear: {:?}", flow.steps);
    }

    #[test]
    fn cycles_terminate() {
        // Mutually referential assignments must not hang the walk.
        let src = "fn f() {\n    let a = b;\n    let b = a;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let a").unwrap() + 4, 50).unwrap();
        assert!(flow.steps.len() < 20, "walk should converge");
    }

    #[test]
    fn depth_limit_is_reported() {
        let src = "fn f() {\n    let a = 1;\n    let b = a;\n    let c = b;\n    let d = c;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let d").unwrap() + 4, 1).unwrap();
        assert!(
            flow.stops.iter().any(|(_, r)| *r == StopReason::DepthLimit),
            "a truncated walk must say so: {:?}",
            flow.stops
        );
    }

    #[test]
    fn weakest_confidence_summarises_the_chain() {
        let src = "fn f() {\n    let a = 1;\n    let b = a;\n}\n";
        let (tmp, index) = workspace(&[("a.rs", src)]);
        let path = tmp.path().join("a.rs");
        let flow = backward(&index, &path, src.find("let b").unwrap() + 4, 5).unwrap();
        assert_eq!(flow.weakest_confidence(), Some(Confidence::Exact));
    }

    #[test]
    fn flow_does_not_apply_to_config_languages() {
        let (tmp, index) = workspace(&[("main.tf", "variable \"x\" {\n  default = 1\n}\n")]);
        let path = tmp.path().join("main.tf");
        assert!(
            !applies_to(&index, &path),
            "config languages get provenance, not dataflow"
        );
    }
}
