use crate::index::{FileInfo, Index};
use crate::model::{Reference, ReferenceKind, Symbol, SymbolId};
use crate::parse::Parsed;
use crate::span::Span;
use tree_sitter::Node;

const READERS: &[&str] = &[
    "print",
    "len",
    "str",
    "repr",
    "sum",
    "sorted",
    "min",
    "max",
    "any",
    "all",
    "enumerate",
    "zip",
    "list",
    "tuple",
    "set",
    "dict",
    "isinstance",
    "log",
    "println",
    "Println",
    "Printf",
    "Sprintf",
    "Sprint",
    "toString",
    "stringify",
    "valueOf",
];

const WRAPPERS: &[&str] = &["reference_expression", "unary_expression"];

pub(super) struct Writes {
    pub values: Vec<Span>,
    pub unread: Vec<String>,
}

struct Passed<'t> {
    call: Node<'t>,
    arguments: Node<'t>,
    argument: Node<'t>,
    by_reference: bool,
}

fn node_of<'t>(parsed: &'t Parsed, span: Span) -> Option<Node<'t>> {
    parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
}

fn takes_address(node: Node<'_>, source: &str) -> bool {
    WRAPPERS.contains(&node.kind()) && source[node.start_byte()..].starts_with('&')
}

fn passed<'t>(parsed: &'t Parsed, span: Span, source: &str) -> Option<Passed<'t>> {
    let mut argument = node_of(parsed, span)?;
    let mut by_reference = false;
    loop {
        let parent = argument.parent()?;
        match parent.kind() {
            "argument_list" | "arguments" => {
                return Some(Passed {
                    call: parent.parent()?,
                    arguments: parent,
                    argument,
                    by_reference,
                })
            }
            _ if takes_address(parent, source) => by_reference = true,
            "parenthesized_expression" => {}
            _ => return None,
        }
        argument = parent;
    }
}

fn receiver_of<'t>(call: Node<'t>) -> Option<Node<'t>> {
    if call.kind() == "method_invocation" {
        return call.child_by_field_name("object");
    }
    let member = call.child_by_field_name("function")?;
    let kinds = [
        "attribute",
        "member_expression",
        "selector_expression",
        "field_expression",
    ];
    if !kinds.contains(&member.kind()) {
        return None;
    }
    ["object", "operand", "value"]
        .iter()
        .find_map(|field| member.child_by_field_name(field))
}

fn method_arguments<'t>(parsed: &'t Parsed, span: Span) -> Option<Node<'t>> {
    let receiver = node_of(parsed, span)?;
    let mut call = receiver.parent()?;
    if call.kind() != "method_invocation" {
        call = call.parent()?;
    }
    (receiver_of(call) == Some(receiver))
        .then(|| call.child_by_field_name("arguments"))
        .flatten()
}

fn holds_many(value: Node<'_>, source: &str) -> bool {
    let text = &source[value.start_byte()..value.end_byte()];
    match value.kind() {
        "list"
        | "dictionary"
        | "set"
        | "list_comprehension"
        | "dictionary_comprehension"
        | "set_comprehension"
        | "array"
        | "object"
        | "new_expression"
        | "object_creation_expression"
        | "array_creation_expression"
        | "composite_literal"
        | "array_expression"
        | "struct_expression" => true,
        "macro_invocation" => text.starts_with("vec!"),
        "call" => text.chars().next().is_some_and(char::is_uppercase),
        "call_expression" => {
            text.contains("::new(")
                || text.contains("::with_capacity(")
                || text.starts_with("make(")
        }
        _ => false,
    }
}

fn many(parsed: &Parsed, source: &str, symbol: &Symbol) -> bool {
    super::value_of_definition(parsed, symbol.full_span, symbol.name_span)
        .is_some_and(|value| holds_many(value, source))
}

fn references_in<'a>(
    index: &'a Index,
    info: &'a FileInfo,
    within: Span,
) -> impl Iterator<Item = &'a Reference> {
    info.references
        .iter()
        .map(|i| &index.references[*i])
        .filter(move |r| within.contains(r.span))
}

fn callee<'a>(index: &'a Index, info: &'a FileInfo, call: Node<'_>) -> Option<&'a Reference> {
    let function = ["function", "name", "constructor"]
        .iter()
        .find_map(|field| call.child_by_field_name(field))?;
    let within = Span::from(function);
    let mut calls = references_in(index, info, within);
    calls.find(|r| r.kind == ReferenceKind::Call && r.span.end == within.end)
}

fn settled(reference: &Reference) -> bool {
    reference.target.is_some() && reference.confidence.is_safe_to_rewrite()
}

pub(super) fn writes_through_calls(
    index: &Index,
    parsed: &Parsed,
    info: &FileInfo,
    source: &str,
    symbol: &Symbol,
) -> Writes {
    let mut writes = Writes {
        values: Vec::new(),
        unread: Vec::new(),
    };
    let many = many(parsed, source, symbol);
    for reference in index.references_to(symbol.id) {
        if reference.file != symbol.file {
            continue;
        }
        if let Some(arguments) = method_arguments(parsed, reference.span).filter(|_| many) {
            writes.values.push(Span::from(arguments));
            continue;
        }
        let Some(passed) = passed(parsed, reference.span, source) else {
            continue;
        };
        if !many && !passed.by_reference {
            continue;
        }
        match callee(index, info, passed.call) {
            Some(called) if settled(called) => {
                let mut cursor = passed.arguments.walk();
                let others = passed
                    .arguments
                    .named_children(&mut cursor)
                    .filter(|other| *other != passed.argument);
                writes.values.extend(others.map(Span::from));
            }
            Some(called) if !READERS.contains(&called.name.as_str()) => {
                writes.unread.push(called.name.clone());
            }
            _ => {}
        }
    }
    writes
}

pub(super) fn written_by_use(
    index: &Index,
    parsed: &Parsed,
    info: &FileInfo,
    source: &str,
    used: Span,
) -> Vec<SymbolId> {
    let Some(mut arguments) = node_of(parsed, used) else {
        return Vec::new();
    };
    for _ in 0..8 {
        if matches!(arguments.kind(), "argument_list" | "arguments") {
            break;
        }
        match arguments.parent() {
            Some(parent) => arguments = parent,
            None => return Vec::new(),
        }
    }
    let Some(call) = arguments.parent() else {
        return Vec::new();
    };
    if !matches!(arguments.kind(), "argument_list" | "arguments") {
        return Vec::new();
    }
    let holder = |at: Node<'_>, by_reference: bool| {
        let within = Span::from(at);
        let reference = references_in(index, info, within).find(|r| r.span == within)?;
        let symbol = index.symbol(reference.target?)?;
        let same_file = symbol.file == reference.file;
        (by_reference || (same_file && many(parsed, source, symbol))).then_some(symbol.id)
    };
    let mut written = Vec::new();
    written.extend(receiver_of(call).and_then(|receiver| holder(receiver, false)));
    if callee(index, info, call).is_some_and(settled) {
        let mut cursor = arguments.walk();
        for other in arguments.named_children(&mut cursor) {
            if Span::from(other).contains(used) {
                continue;
            }
            let by_reference = takes_address(other, source);
            let inner = match by_reference {
                true => other.named_child(other.named_child_count().saturating_sub(1) as u32),
                false => Some(other),
            };
            written.extend(inner.and_then(|inner| holder(inner, by_reference)));
        }
    }
    written
}
