use super::{is_plain_name, named_children, text, Family, FunctionValueBinding};
use crate::index::Index;
use crate::model::{Symbol, SymbolId, SymbolKind};
use std::collections::HashMap;
use std::path::Path;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Passed {
    pub(super) callee_offset: usize,
    pub(super) position: usize,
    pub(super) value_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Implied {
    pub(super) offset: usize,
    pub(super) owner: String,
    pub(super) method: &'static str,
    pub(super) owner_offset: Option<usize>,
    pub(super) below: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Wrapped {
    pub(super) name_offset: usize,
    pub(super) wrapper_offset: usize,
}

fn leaf<'t>(node: Node<'t>, source: &str) -> Option<Node<'t>> {
    let mut node = node;
    while node.child_count() == 1 {
        node = node.child(0)?;
    }
    (node.child_count() == 0 && is_plain_name(text(node, source))).then_some(node)
}

fn field<'t>(node: Node<'t>, names: &[&str]) -> Option<Node<'t>> {
    names.iter().find_map(|name| node.child_by_field_name(name))
}

pub(super) fn collect_table(node: Node, source: &str, out: &mut Vec<FunctionValueBinding>) {
    const HOLDERS: [&str; 8] = [
        "assignment",
        "variable_declarator",
        "var_spec",
        "short_var_declaration",
        "let_declaration",
        "const_item",
        "static_item",
        "const_spec",
    ];
    const TABLES: [&str; 7] = [
        "dictionary",
        "list",
        "tuple",
        "object",
        "array",
        "literal_value",
        "array_expression",
    ];
    if !HOLDERS.contains(&node.kind()) {
        return;
    }
    let name = field(node, &["name", "left", "pattern"]).and_then(|name| leaf(name, source));
    let (Some(name), Some(mut table)) = (name, field(node, &["value", "right"])) else {
        return;
    };
    if table.kind() == "expression_list" && table.named_child_count() == 1 {
        table = table.named_child(0).expect("one child");
    }
    if table.kind() == "composite_literal" {
        match table.child_by_field_name("body") {
            Some(body) => table = body,
            None => return,
        }
    }
    if !TABLES.contains(&table.kind()) {
        return;
    }
    for element in named_children(table) {
        let value = match element.kind() {
            "pair" => element.child_by_field_name("value"),
            "keyed_element" => named_children(element).into_iter().last(),
            _ => Some(element),
        };
        if let Some(value) = value.and_then(|value| leaf(value, source)) {
            out.push(FunctionValueBinding {
                name: text(name, source).to_string(),
                name_offset: name.start_byte(),
                value_offset: value.start_byte(),
                owner: None,
            });
        }
    }
}

fn called_name<'t>(function: Node<'t>, source: &str) -> Option<Node<'t>> {
    if let Some(name) = leaf(function, source) {
        return Some(name);
    }
    let last = named_children(function).into_iter().last()?;
    (last.child_count() == 0 && is_plain_name(text(last, source))).then_some(last)
}

pub(super) fn collect_passed(
    node: Node,
    source: &str,
    passed: &mut Vec<Passed>,
    wrapped: &mut Vec<Wrapped>,
) {
    if node.kind() == "decorated_definition" {
        let name = node
            .child_by_field_name("definition")
            .and_then(|definition| definition.child_by_field_name("name"));
        let Some(name) = name else {
            return;
        };
        let decorators = named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "decorator");
        for wrapper in decorators.filter_map(|decorator| leaf(decorator.named_child(0)?, source)) {
            passed.push(Passed {
                callee_offset: wrapper.start_byte(),
                position: 0,
                value_offset: name.start_byte(),
            });
            wrapped.push(Wrapped {
                name_offset: name.start_byte(),
                wrapper_offset: wrapper.start_byte(),
            });
        }
        return;
    }
    if !matches!(
        node.kind(),
        "call" | "call_expression" | "method_invocation"
    ) {
        return;
    }
    let callee = match field(node, &["function"]) {
        Some(function) => called_name(function, source),
        None => node.child_by_field_name("name"),
    };
    let (Some(callee), Some(arguments)) = (callee, node.child_by_field_name("arguments")) else {
        return;
    };
    let arguments = named_children(arguments)
        .into_iter()
        .filter(|argument| !argument.kind().contains("comment"));
    for (position, argument) in arguments.enumerate() {
        if let Some(value) = leaf(argument, source) {
            passed.push(Passed {
                callee_offset: callee.start_byte(),
                position,
                value_offset: value.start_byte(),
            });
        }
    }
}

fn made(node: Node, family: Family, source: &str) -> Option<String> {
    let mut node = node;
    while node.kind() == "parenthesized_expression" && node.named_child_count() == 1 {
        node = node.named_child(0)?;
    }
    let name = match (family, node.kind()) {
        (Family::Python | Family::Rust, "call" | "call_expression") => {
            leaf(node.child_by_field_name("function")?, source)?
        }
        (Family::Rust, "struct_expression") => leaf(node.child_by_field_name("name")?, source)?,
        (Family::Rust, "identifier") => node,
        (Family::Java, "object_creation_expression") => {
            leaf(node.child_by_field_name("type")?, source)?
        }
        _ => return None,
    };
    let name = text(name, source);
    name.starts_with(|first: char| first.is_uppercase())
        .then(|| name.to_string())
}

fn python_operator(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "__add__",
        "-" => "__sub__",
        "*" => "__mul__",
        "/" => "__truediv__",
        "//" => "__floordiv__",
        "%" => "__mod__",
        "**" => "__pow__",
        "@" => "__matmul__",
        "&" => "__and__",
        "|" => "__or__",
        "^" => "__xor__",
        "<<" => "__lshift__",
        ">>" => "__rshift__",
        "==" => "__eq__",
        "!=" => "__ne__",
        "<" => "__lt__",
        "<=" => "__le__",
        ">" => "__gt__",
        ">=" => "__ge__",
        _ => return None,
    })
}

fn python_builtin(name: &str) -> Option<&'static str> {
    Some(match name {
        "len" => "__len__",
        "str" => "__str__",
        "repr" => "__repr__",
        "iter" => "__iter__",
        "next" => "__next__",
        "bool" => "__bool__",
        "hash" => "__hash__",
        "abs" => "__abs__",
        "int" => "__int__",
        "float" => "__float__",
        _ => return None,
    })
}

fn rust_operator(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "add",
        "-" => "sub",
        "*" => "mul",
        "/" => "div",
        "%" => "rem",
        "==" | "!=" => "eq",
        "<" | "<=" | ">" | ">=" => "partial_cmp",
        _ => return None,
    })
}

fn operator<'a>(node: Node, source: &'a str) -> Option<&'a str> {
    let named = node.child_by_field_name("operator");
    let between = || (0..node.child_count()).filter_map(|at| node.child(at));
    let found = named.or_else(|| between().find(|child| !child.is_named()))?;
    Some(text(found, source).trim())
}

fn is_parameter(function: Node, source: &str) -> bool {
    let name = text(function, source);
    let names = |parameters: Node| {
        named_children(parameters).into_iter().any(|parameter| {
            let named = match parameter.kind() {
                "identifier" => Some(parameter),
                _ => parameter
                    .child_by_field_name("name")
                    .or_else(|| parameter.named_child(0)),
            };
            named.is_some_and(|named| text(named, source) == name)
        })
    };
    let mut at = function;
    while let Some(parent) = at.parent() {
        let declares = matches!(parent.kind(), "function_definition" | "lambda")
            && parent.child_by_field_name("parameters").is_some_and(names);
        if declares {
            return true;
        }
        at = parent;
    }
    false
}

fn builtin_called(function: Node, source: &str) -> Option<&'static str> {
    let plain = function.kind() == "identifier" && !is_parameter(function, source);
    plain
        .then(|| python_builtin(text(function, source)))
        .flatten()
}

fn constructed(node: Node, source: &str) -> Option<(String, usize)> {
    let function = node.child_by_field_name("function")?;
    let name = called_name(function, source)?;
    Some((text(name, source).to_string(), name.start_byte()))
}

fn is_self(node: Node, source: &str) -> bool {
    node.kind() == "identifier" && text(node, source) == "self"
}

fn class_around(node: Node, source: &str) -> Option<String> {
    let mut at = node;
    let mut inside_function = false;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "function_definition" => inside_function = true,
            "class_definition" => {
                let name = parent.child_by_field_name("name")?;
                return inside_function.then(|| text(name, source).to_string());
            }
            _ => {}
        }
        at = parent;
    }
    None
}

fn subscript_methods(node: Node) -> &'static [&'static str] {
    let Some(parent) = node.parent() else {
        return &["__getitem__"];
    };
    let written = parent.child_by_field_name("left").map(|left| left.id()) == Some(node.id());
    match (parent.kind(), written) {
        ("assignment", true) => &["__setitem__"],
        ("augmented_assignment", true) => &["__getitem__", "__setitem__"],
        ("delete_statement", _) => &["__delitem__"],
        _ => &["__getitem__"],
    }
}

enum Held {
    Built(String, usize),
    Alias(String),
    Mixed,
    Absent,
}

fn on_self<'s>(node: Node, source: &'s str) -> Option<&'s str> {
    let object = node.child_by_field_name("object")?;
    let name = node.child_by_field_name("attribute")?;
    (node.kind() == "attribute" && is_self(object, source)).then(|| text(name, source))
}

fn returned_field(decorated: Node, name: &str, source: &str) -> Option<String> {
    let definition = decorated.child_by_field_name("definition")?;
    let named = definition.child_by_field_name("name")?;
    let reads = named_children(decorated)
        .into_iter()
        .filter(|child| child.kind() == "decorator")
        .filter_map(|decorator| decorator.named_child(0))
        .any(|mark| {
            let written = text(mark, source);
            matches!(
                written.rsplit('.').next().unwrap_or(written),
                "property" | "cached_property"
            )
        });
    if !reads || text(named, source) != name {
        return None;
    }
    let steps: Vec<Node> = named_children(definition.child_by_field_name("body")?)
        .into_iter()
        .filter(|step| step.named_child(0).map(|inner| inner.kind()) != Some("string"))
        .collect();
    let [only] = steps.as_slice() else {
        return None;
    };
    let value = only.named_child(0)?;
    (only.kind() == "return_statement")
        .then(|| on_self(value, source))
        .flatten()
        .map(str::to_string)
}

fn held_in(class: Node, name: &str, source: &str) -> Held {
    let Some(body) = class.child_by_field_name("body") else {
        return Held::Absent;
    };
    let alias = named_children(body)
        .into_iter()
        .filter(|member| member.kind() == "decorated_definition")
        .find_map(|member| returned_field(member, name, source));
    let mut found: Option<(String, usize)> = None;
    let mut pending = vec![body];
    while let Some(at) = pending.pop() {
        if at.kind() == "class_definition" {
            continue;
        }
        let assigned = at.kind() == "assignment"
            && at
                .child_by_field_name("left")
                .is_some_and(|left| on_self(left, source) == Some(name));
        if assigned {
            let built = at
                .child_by_field_name("right")
                .filter(|right| right.kind() == "call")
                .and_then(|right| constructed(right, source));
            let same = |known: &(String, usize)| Some(&known.0) == built.as_ref().map(|new| &new.0);
            if built.is_none() || found.as_ref().is_some_and(|known| !same(known)) {
                return Held::Mixed;
            }
            found = built;
        }
        pending.extend(named_children(at));
    }
    match (found, alias) {
        (Some((owner, at)), _) => Held::Built(owner, at),
        (None, Some(other)) => Held::Alias(other),
        (None, None) => Held::Absent,
    }
}

fn only_base<'t>(class: Node<'t>, source: &str) -> Option<Node<'t>> {
    let bases = named_children(class.child_by_field_name("superclasses")?);
    let [base] = bases.as_slice() else {
        return None;
    };
    let wanted = (base.kind() == "identifier").then(|| text(*base, source))?;
    let mut root = class;
    while let Some(parent) = root.parent() {
        root = parent;
    }
    let declared: Vec<Node> = named_children(root)
        .into_iter()
        .map(|top| match top.kind() {
            "decorated_definition" => top.child_by_field_name("definition").unwrap_or(top),
            _ => top,
        })
        .filter(|top| top.kind() == "class_definition")
        .filter(|top| {
            top.child_by_field_name("name")
                .map(|name| text(name, source))
                == Some(wanted)
        })
        .collect();
    let [found] = declared.as_slice() else {
        return None;
    };
    Some(*found)
}

fn held_class(node: Node, source: &str) -> Option<(String, usize)> {
    let mut name = on_self(node, source)?.to_string();
    let mut class = node;
    while class.kind() != "class_definition" {
        class = class.parent()?;
    }
    for _ in 0..8 {
        match held_in(class, &name, source) {
            Held::Built(owner, at) => return Some((owner, at)),
            Held::Mixed => return None,
            Held::Alias(other) => name = other,
            Held::Absent => {
                let private = name.starts_with("__") && !name.ends_with("__");
                class = (!private).then(|| only_base(class, source)).flatten()?;
            }
        }
    }
    None
}

fn with_values(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "with_clause")
        .flat_map(named_children)
        .filter_map(|item| item.child_by_field_name("value"))
        .map(|value| match value.kind() {
            "as_pattern" => value.named_child(0).unwrap_or(value),
            _ => value,
        })
        .collect()
}

fn collect_on_self(node: Node, source: &str, out: &mut Vec<Implied>) {
    let (operand, methods): (Option<Node>, Vec<&'static str>) = match node.kind() {
        "subscript" => (
            node.child_by_field_name("value"),
            subscript_methods(node).to_vec(),
        ),
        "comparison_operator" => {
            match matches!(operator(node, source), Some("in" | "not in" | "not")) {
                true => (node.named_child(1), vec!["__contains__"]),
                false => (
                    node.named_child(0),
                    operator(node, source)
                        .and_then(python_operator)
                        .into_iter()
                        .collect(),
                ),
            }
        }
        "binary_operator" => (
            field(node, &["left"]),
            operator(node, source)
                .and_then(python_operator)
                .into_iter()
                .collect(),
        ),
        "call" => {
            let function = node.child_by_field_name("function");
            let builtin = function.and_then(|function| builtin_called(function, source));
            match builtin {
                Some(method) => (
                    node.child_by_field_name("arguments")
                        .and_then(|arguments| arguments.named_child(0)),
                    vec![method],
                ),
                None => (function, vec!["__call__"]),
            }
        }
        "for_statement" => (node.child_by_field_name("right"), vec!["__iter__"]),
        "with_statement" => {
            for value in with_values(node) {
                push_on_self(value, value, &["__enter__", "__exit__"], source, out);
            }
            return;
        }
        _ => return,
    };
    if let Some(operand) = operand {
        push_on_self(node, operand, &methods, source, out);
    }
}

fn push_on_self(
    node: Node,
    operand: Node,
    methods: &[&'static str],
    source: &str,
    out: &mut Vec<Implied>,
) {
    let held = match is_self(operand, source) {
        true => class_around(node, source).map(|owner| (owner, None, true)),
        false => held_class(operand, source).map(|(owner, at)| (owner, Some(at), false)),
    };
    let Some((owner, owner_offset, below)) = held else {
        return;
    };
    for method in methods.iter().copied() {
        out.push(Implied {
            offset: node.start_byte(),
            owner: owner.clone(),
            method,
            owner_offset,
            below,
        });
    }
}

pub(super) fn collect_property(node: Node, source: &str, out: &mut Vec<usize>) {
    const MARKS: [&str; 5] = ["property", "cached_property", "setter", "getter", "deleter"];
    if node.kind() != "decorated_definition" {
        return;
    }
    let name = node
        .child_by_field_name("definition")
        .filter(|definition| definition.kind() == "function_definition")
        .and_then(|definition| definition.child_by_field_name("name"));
    let marked = named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "decorator")
        .filter_map(|decorator| decorator.named_child(0))
        .any(|mark| {
            let written = text(mark, source);
            let last = written.rsplit('.').next().unwrap_or(written);
            MARKS.contains(&last)
        });
    if let (Some(name), true) = (name, marked) {
        out.push(name.start_byte());
    }
}

pub(super) fn collect_implied(node: Node, family: Family, source: &str, out: &mut Vec<Implied>) {
    if family == Family::Python {
        collect_on_self(node, source, out);
        let built = (node.kind() == "call").then(|| constructed(node, source));
        if let Some((owner, named_at)) = built.flatten() {
            out.push(Implied {
                offset: node.start_byte(),
                owner,
                method: "__init__",
                owner_offset: Some(named_at),
                below: false,
            });
        }
    }
    let mut push = |at: Node, owner: Option<String>, method: Option<&'static str>| {
        if let (Some(owner), Some(method)) = (owner, method) {
            out.push(Implied {
                offset: at.start_byte(),
                owner,
                method,
                owner_offset: None,
                below: false,
            });
        }
    };
    let left = field(node, &["left"]);
    let made_left = || left.and_then(|left| made(left, family, source));
    match (family, node.kind()) {
        (Family::Python, "call") => {
            let Some(function) = node.child_by_field_name("function") else {
                return;
            };
            let first = node
                .child_by_field_name("arguments")
                .and_then(|arguments| arguments.named_child(0));
            let owner = first.and_then(|first| made(first, family, source));
            push(function, owner, builtin_called(function, source));
        }
        (Family::Python, "binary_operator" | "comparison_operator") => {
            let method = operator(node, source).and_then(python_operator);
            let first = left.or_else(|| node.named_child(0));
            push(
                node,
                first.and_then(|first| made(first, family, source)),
                method,
            );
        }
        (Family::Python, "with_statement") => {
            let clauses = named_children(node)
                .into_iter()
                .filter(|child| child.kind() == "with_clause");
            for item in clauses.flat_map(named_children) {
                let Some(mut value) = item.child_by_field_name("value") else {
                    continue;
                };
                if value.kind() == "as_pattern" {
                    value = value.named_child(0).unwrap_or(value);
                }
                let owner = made(value, family, source);
                push(value, owner.clone(), Some("__enter__"));
                push(value, owner, Some("__exit__"));
            }
        }
        (Family::Rust, "binary_expression") => {
            let method = operator(node, source).and_then(rust_operator);
            push(node, made_left(), method);
        }
        (Family::Rust, "call_expression") => {
            let Some(function) = node.child_by_field_name("function") else {
                return;
            };
            let shows = function.kind() == "field_expression"
                && field(function, &["field"]).map(|name| text(name, source)) == Some("to_string");
            let owner = field(function, &["value"]).and_then(|value| made(value, family, source));
            push(function, owner, shows.then_some("fmt"));
        }
        (Family::Rust, "let_declaration") => {
            let owner = field(node, &["value"]).and_then(|value| made(value, family, source));
            push(node, owner, Some("drop"));
        }
        (Family::Java, "binary_expression") => {
            let joins = operator(node, source) == Some("+");
            let sides = [left, field(node, &["right"])];
            let text_side = sides
                .iter()
                .flatten()
                .any(|side| side.kind() == "string_literal");
            let owner = sides
                .iter()
                .flatten()
                .find_map(|side| made(*side, family, source));
            push(node, owner, (joins && text_side).then_some("toString"));
        }
        _ => {}
    }
}

pub(super) struct Places {
    spans: Vec<(usize, usize, SymbolId)>,
}

impl Places {
    pub(super) fn of(index: &Index, path: &Path) -> Self {
        let mut spans = Vec::new();
        if let Some(info) = index.file(path) {
            let references = info.references.iter().map(|at| &index.references[*at]);
            for reference in references {
                if let Some(target) = reference.target {
                    spans.push((reference.span.start, reference.span.end, target));
                }
            }
            for symbol in info.symbols.iter().filter_map(|id| index.symbol(*id)) {
                spans.push((symbol.name_span.start, symbol.name_span.end, symbol.id));
            }
        }
        spans.sort_by_key(|span| span.0);
        Places { spans }
    }

    pub(super) fn at<'i>(&self, index: &'i Index, offset: usize) -> Option<&'i Symbol> {
        let upto = self.spans.partition_point(|span| span.0 <= offset);
        let mut near = self.spans[..upto].iter().rev().take(8);
        let found = near.find(|span| offset < span.1)?;
        index.symbol(found.2)
    }
}

pub(super) fn parameters(index: &Index, path: &Path) -> HashMap<SymbolId, Vec<SymbolId>> {
    let mut owned: HashMap<SymbolId, Vec<SymbolId>> = HashMap::new();
    let Some(info) = index.file(path) else {
        return owned;
    };
    let symbols: Vec<&Symbol> = info
        .symbols
        .iter()
        .filter_map(|id| index.symbol(*id))
        .collect();
    let mut callables: Vec<&Symbol> = symbols
        .iter()
        .copied()
        .filter(|symbol| symbol.kind.is_callable())
        .collect();
    callables.sort_by_key(|symbol| symbol.full_span.start);
    let mut named: Vec<&Symbol> = symbols
        .iter()
        .copied()
        .filter(|symbol| symbol.kind == SymbolKind::Parameter)
        .filter(|symbol| !matches!(symbol.name.as_str(), "self" | "cls" | "this"))
        .collect();
    named.sort_by_key(|symbol| symbol.name_span.start);
    for parameter in named {
        let at = parameter.name_span.start;
        let upto = callables.partition_point(|callable| callable.full_span.start <= at);
        let owner = callables[..upto]
            .iter()
            .rev()
            .find(|callable| callable.full_span.contains_offset(at));
        if let Some(owner) = owner {
            owned.entry(owner.id).or_default().push(parameter.id);
        }
    }
    owned
}
