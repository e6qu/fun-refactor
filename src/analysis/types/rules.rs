use super::{element_type, infer_expression, resolve_in_workspace, Basis, Inferred};
use crate::index::Index;
use crate::lang::Language;
use crate::model::Symbol;
use crate::span::Span;
use tree_sitter::Node;

const TABLE: &str = include_str!("rules.txt");
const HOPS: usize = 4;
const GROWS: &[&str] = &[
    ".append(",
    ".extend(",
    ".insert(",
    ".add(",
    ".update(",
    ".setdefault(",
    " += ",
];
const GO_KINDS: &[&str] = &[
    "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64",
    "uintptr", "float32", "float64", "string", "bool", "byte", "rune",
];
const RUST_WHOLE: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
];
const RUST_REAL: &[&str] = &["f32", "f64"];
const TS_SPACES: &[&str] = &[
    "Math", "JSON", "Number", "String", "Object", "Array", "Date",
];
const TS_MADE: &[&str] = &[
    "Map", "Set", "Date", "RegExp", "Error", "WeakMap", "WeakSet", "URL",
];
const PATTERNS: &[&str] = &[
    "pattern_list",
    "tuple_pattern",
    "array_pattern",
    "expression_list",
];
const WRITTEN: &[&str] = &[
    "expression_list",
    "tuple",
    "list",
    "array",
    "tuple_expression",
];

fn stated(code: &str, kind: &str, key: &str) -> Option<&'static str> {
    TABLE.lines().find_map(|line| {
        let (left, result) = line.split_once(" = ")?;
        let mut fields = left.split_whitespace();
        let fits = fields.next() == Some(code)
            && fields.next() == Some(kind)
            && fields.next() == Some(key);
        fits.then_some(result.trim())
    })
}

fn closed(written: &str) -> Option<&str> {
    let mut depth = 0usize;
    for (at, c) in written.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(written[at + 1..].trim());
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top(written: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, c) in written.char_indices() {
        match c {
            '(' | '[' | '<' | '{' => depth += 1,
            ')' | ']' | '>' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(written[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(written[start..].trim());
    parts
}

fn promoted(kind: &str) -> Option<usize> {
    match kind {
        "byte" | "short" | "char" | "int" => Some(0),
        "long" => Some(1),
        "float" => Some(2),
        "double" => Some(3),
        _ => None,
    }
}

fn rust_suffix(text: &str) -> Option<&'static str> {
    let real = match text.starts_with("0x") {
        true => &RUST_REAL[..0],
        false => RUST_REAL,
    };
    let found = RUST_WHOLE
        .iter()
        .chain(real)
        .filter(|kind| text.ends_with(**kind));
    found.max_by_key(|kind| kind.len()).copied()
}

fn top(node: Node<'_>) -> Node<'_> {
    let mut here = node;
    while let Some(outer) = here.parent() {
        here = outer;
    }
    here
}

fn named(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.kind().contains("comment"))
        .collect()
}

struct Reading<'a> {
    index: &'a Index,
    from: &'a Symbol,
    source: &'a str,
    depth: usize,
}

impl<'a> Reading<'a> {
    fn text(&self, node: Node<'_>) -> &'a str {
        Span::from(node).text(self.source).trim()
    }

    fn field(&self, node: Node<'_>, name: &str) -> &'a str {
        match node.child_by_field_name(name) {
            Some(child) => self.text(child),
            None => "",
        }
    }

    fn found(&self, node: Node<'_>) -> Option<Inferred> {
        infer_expression(self.index, self.from, self.source, node, self.depth)
    }

    fn kind(&self, node: Node<'_>) -> Option<String> {
        self.found(node).map(|found| found.ty)
    }

    fn free(&self, name: &str) -> bool {
        resolve_in_workspace(self.index, self.from, name).is_none()
    }

    fn same(&self, nodes: &[Node<'_>]) -> Option<String> {
        let (first, rest) = nodes.split_first()?;
        let first = self.kind(*first)?;
        let all = rest
            .iter()
            .all(|one| self.kind(*one).as_deref() == Some(first.as_str()));
        all.then_some(first)
    }

    fn steady(&self, name: &str) -> bool {
        let grows = GROWS
            .iter()
            .any(|grow| self.source.contains(&format!("{name}{grow}")));
        let opens = format!("{name}[");
        let stores = self.source.lines().any(|line| {
            let line = line.trim_start();
            let after = line.strip_prefix(&opens).and_then(closed_line);
            after.is_some_and(|rest| rest.starts_with('=') && !rest.starts_with("=="))
        });
        !grows && !stores
    }

    fn bound<'t>(&self, node: Node<'t>) -> Option<Node<'t>> {
        let name = self.text(node);
        let target = resolve_in_workspace(self.index, self.from, name)?;
        let other = self.index.symbol(target)?;
        if other.file != self.from.file || !self.steady(name) {
            return None;
        }
        let whole = other.full_span;
        let mut here = top(node).descendant_for_byte_range(whole.start, whole.end);
        for _ in 0..4 {
            let at = here?;
            let value = crate::parse::declaration_value(at);
            if let Some(value) = value.filter(|value| Span::from(*value) != other.name_span) {
                return Some(value);
            }
            here = at.parent();
        }
        None
    }

    fn item(&self, node: Node<'_>, keyed: bool, hops: usize) -> Option<String> {
        if hops >= HOPS {
            return None;
        }
        match node.kind() {
            "list" | "tuple" | "set" => self.same(&named(node)),
            "dictionary" => {
                let side = match keyed {
                    true => "value",
                    false => "key",
                };
                let pairs = named(node);
                let sides = pairs.iter().map(|pair| pair.child_by_field_name(side));
                let sides: Option<Vec<Node<'_>>> = sides.collect();
                self.same(&sides?)
            }
            "string" => Some("str".to_string()),
            "identifier" => {
                let value = self.bound(node)?;
                self.item(value, keyed, hops + 1)
            }
            "call" => {
                let function = node.child_by_field_name("function")?;
                let given = named(node.child_by_field_name("arguments")?);
                match function.kind() {
                    "identifier" if self.free(self.text(function)) => match self.text(function) {
                        "range" => Some("int".to_string()),
                        "sorted" | "list" | "reversed" | "set" | "tuple" => {
                            self.item(*given.first()?, false, hops + 1)
                        }
                        _ => None,
                    },
                    "attribute" => {
                        let object = function.child_by_field_name("object")?;
                        match self.field(function, "attribute") {
                            "split" | "rsplit" | "splitlines" => {
                                (self.kind(object)? == "str").then(|| "str".to_string())
                            }
                            "keys" => self.item(object, false, hops + 1),
                            "values" => self.item(object, true, hops + 1),
                            "copy" => self.item(object, keyed, hops + 1),
                            _ => None,
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn python(&self, node: Node<'_>) -> Option<String> {
        match node.kind() {
            "comparison_operator" | "not_operator" => Some("bool".to_string()),
            "boolean_operator" => {
                let left = node.child_by_field_name("left")?;
                let right = node.child_by_field_name("right")?;
                self.same(&[left, right])
            }
            "unary_operator" => {
                let kind = self.kind(node.child_by_field_name("argument")?)?;
                matches!(kind.as_str(), "int" | "float").then_some(kind)
            }
            "binary_operator" => {
                let left = self.kind(node.child_by_field_name("left")?)?;
                let right_node = node.child_by_field_name("right")?;
                let right = self.kind(right_node)?;
                let operator = self.field(node, "operator");
                let number = |kind: &str| matches!(kind, "int" | "float" | "bool");
                let real = left == "float" || right == "float";
                match (number(&left) && number(&right), operator) {
                    (true, "/") => Some("float".to_string()),
                    (true, "+" | "-" | "*" | "//" | "%" | "**") if real => {
                        Some("float".to_string())
                    }
                    (true, "**") => (right_node.kind() == "integer").then(|| "int".to_string()),
                    (true, "+" | "-" | "*" | "//" | "%" | "<<" | ">>") => Some("int".to_string()),
                    (false, "*") if right == "int" && matches!(left.as_str(), "str" | "list") => {
                        Some(left)
                    }
                    (false, "%") if left == "str" => Some(left),
                    _ => None,
                }
            }
            "subscript" => {
                let value = node.child_by_field_name("value")?;
                let index = node.child_by_field_name("subscript")?;
                let held = self.kind(value).unwrap_or_default();
                let cut = index.kind() == "slice";
                let whole = ["str", "list", "tuple", "bytes"].contains(&held.as_str());
                if cut {
                    return whole.then_some(held);
                }
                if held == "str" {
                    return Some(held);
                }
                self.item(value, true, 0)
            }
            "call" => {
                let function = node.child_by_field_name("function")?;
                let given = named(node.child_by_field_name("arguments")?);
                match function.kind() {
                    "identifier" => {
                        let name = self.text(function);
                        if !self.free(name) {
                            return None;
                        }
                        let number = |kind: &String| matches!(kind.as_str(), "int" | "float");
                        match (name, given.as_slice()) {
                            ("abs", [only]) => self.kind(*only).filter(number),
                            ("round", [only]) => {
                                self.kind(*only).filter(number).map(|_| "int".to_string())
                            }
                            ("sum", [only]) => self.item(*only, false, 0).filter(number),
                            ("max" | "min", [only]) => self.item(*only, false, 0),
                            ("max" | "min", several) => self.same(several),
                            _ => stated("py", "call", name).map(str::to_string),
                        }
                    }
                    "attribute" => {
                        let object = function.child_by_field_name("object")?;
                        let held = self.kind(object)?;
                        let key = format!("{held}.{}", self.field(function, "attribute"));
                        match stated("py", "method", &key)? {
                            "@element" => self.item(object, false, 0),
                            other => Some(other.to_string()),
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn typescript(&self, node: Node<'_>) -> Option<String> {
        match node.kind() {
            "regex" => Some("RegExp".to_string()),
            "unary_expression" => {
                let argument = node.child_by_field_name("argument")?;
                match self.field(node, "operator") {
                    "!" => Some("boolean".to_string()),
                    "typeof" => Some("string".to_string()),
                    "-" | "+" | "~" => self.kind(argument).filter(|kind| kind == "number"),
                    _ => None,
                }
            }
            "binary_expression" => {
                let left = node.child_by_field_name("left")?;
                let right = node.child_by_field_name("right")?;
                match self.field(node, "operator") {
                    "&&" | "||" | "??" => self.same(&[left, right]),
                    "in" | "instanceof" => Some("boolean".to_string()),
                    _ => None,
                }
            }
            "subscript_expression" => {
                let held = self.kind(node.child_by_field_name("object")?)?;
                if let Some(element) = held.strip_suffix("[]") {
                    return Some(element.to_string());
                }
                (held == "string").then_some(held)
            }
            "new_expression" => {
                let made = node.child_by_field_name("constructor")?;
                let name = self.text(made);
                let known = made.kind() == "identifier" && TS_MADE.contains(&name);
                if !known || !self.free(name) {
                    return None;
                }
                Some(format!("{name}{}", self.field(node, "type_arguments")))
            }
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                match function.kind() {
                    "identifier" => {
                        let name = self.text(function);
                        let free = self.free(name);
                        stated("ts", "call", name)
                            .filter(|_| free)
                            .map(str::to_string)
                    }
                    "member_expression" => {
                        let object = function.child_by_field_name("object")?;
                        let property = self.field(function, "property");
                        let space = self.text(object);
                        if object.kind() == "identifier" && TS_SPACES.contains(&space) {
                            let key = format!("{space}.{property}");
                            let free = self.free(space);
                            let found = stated("ts", "static", &key).filter(|_| free);
                            return found.map(str::to_string);
                        }
                        let held = self.kind(object)?;
                        let owner = match held.ends_with("[]") {
                            true => "array",
                            false => held.split('<').next().unwrap_or(&held),
                        };
                        match stated("ts", "method", &format!("{owner}.{property}"))? {
                            "@self" => Some(held.clone()),
                            other => Some(other.to_string()),
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn go(&self, node: Node<'_>) -> Option<String> {
        match node.kind() {
            "unary_expression" => {
                let held = self.kind(node.child_by_field_name("operand")?);
                match self.field(node, "operator") {
                    "!" => Some("bool".to_string()),
                    "-" | "+" | "^" => held,
                    "*" => held?.strip_prefix('*').map(str::to_string),
                    _ => None,
                }
            }
            "binary_expression" => {
                let left = node.child_by_field_name("left")?;
                let right = node.child_by_field_name("right")?;
                let plain =
                    |node: Node<'_>| ["int_literal", "float_literal"].contains(&node.kind());
                let operator = self.field(node, "operator");
                if !["+", "-", "*", "/"].contains(&operator) {
                    return None;
                }
                let typed = match (plain(left), plain(right)) {
                    (true, false) => self.kind(right)?,
                    (false, true) => self.kind(left)?,
                    _ => return None,
                };
                let numeric = GO_KINDS.contains(&typed.as_str())
                    && !["string", "bool"].contains(&typed.as_str());
                numeric.then_some(typed)
            }
            "index_expression" => {
                let held = self.kind(node.child_by_field_name("operand")?)?;
                match held.as_str() {
                    "string" => Some("byte".to_string()),
                    _ => closed(&held)
                        .filter(|rest| !rest.is_empty())
                        .map(str::to_string),
                }
            }
            "slice_expression" => {
                let held = self.kind(node.child_by_field_name("operand")?)?;
                if held == "string" || held.starts_with("[]") {
                    return Some(held);
                }
                let rest = closed(&held).filter(|_| held.starts_with('['))?;
                Some(format!("[]{rest}"))
            }
            "func_literal" => {
                let takes = self.field(node, "parameters");
                let gives = self.field(node, "result");
                match (takes, gives.is_empty()) {
                    ("()", true) => Some("func()".to_string()),
                    ("()", false) => Some(format!("func() {gives}")),
                    _ => None,
                }
            }
            "type_conversion_expression" => Some(self.field(node, "type").to_string()),
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                let given = named(node.child_by_field_name("arguments")?);
                match function.kind() {
                    "identifier" => {
                        let name = self.text(function);
                        if !self.free(name) {
                            return None;
                        }
                        let first = given.first().copied();
                        match name {
                            "append" | "min" | "max" => self.kind(first?),
                            "make" => Some(self.text(first?).to_string()),
                            "new" => Some(format!("*{}", self.text(first?))),
                            "copy" => Some("int".to_string()),
                            _ => GO_KINDS.contains(&name).then(|| name.to_string()),
                        }
                    }
                    "selector_expression" => {
                        let space = function.child_by_field_name("operand")?;
                        let name = self.text(space);
                        if space.kind() != "identifier" || !self.free(name) {
                            return None;
                        }
                        let key = format!("{name}.{}", self.field(function, "field"));
                        stated("go", "static", &key).map(str::to_string)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn java(&self, node: Node<'_>) -> Option<String> {
        match node.kind() {
            "unary_expression" => {
                let held = self.kind(node.child_by_field_name("operand")?);
                match self.field(node, "operator") {
                    "!" => Some("boolean".to_string()),
                    "-" | "+" => {
                        let held = held?;
                        let wide = ["int", "long", "float", "double"];
                        promoted(&held).map(|rank| wide[rank].to_string())
                    }
                    _ => None,
                }
            }
            "instanceof_expression" => Some("boolean".to_string()),
            "cast_expression" => Some(self.field(node, "type").to_string()),
            "object_creation_expression" => {
                let made = self.field(node, "type");
                (!made.is_empty() && !made.contains("<>")).then(|| made.to_string())
            }
            "array_creation_expression" => {
                let element = self.field(node, "type");
                let whole = self.text(node);
                let written = whole.split('{').next().unwrap_or(whole);
                let depth = written.matches('[').count();
                (depth > 0).then(|| format!("{element}{}", "[]".repeat(depth)))
            }
            "array_access" => {
                let held = self.kind(node.child_by_field_name("array")?)?;
                held.strip_suffix("[]").map(str::to_string)
            }
            "method_invocation" => {
                let name = self.field(node, "name");
                let object = node.child_by_field_name("object")?;
                let given = named(node.child_by_field_name("arguments")?);
                let space = self.text(object);
                let class = space.starts_with(|c: char| c.is_ascii_uppercase());
                if object.kind() == "identifier" && class && self.free(space) {
                    return match stated("java", "static", &format!("{space}.{name}"))? {
                        "@first" => self.kind(*given.first()?),
                        "@promoted" => {
                            let kinds = given.iter().map(|one| self.kind(*one));
                            let kinds: Option<Vec<String>> = kinds.collect();
                            let kinds = kinds?;
                            let ranks = kinds.iter().map(|kind| promoted(kind));
                            let ranks: Option<Vec<usize>> = ranks.collect();
                            let widest = ranks?.into_iter().max()?;
                            Some(["int", "long", "float", "double"][widest].to_string())
                        }
                        other => Some(other.to_string()),
                    };
                }
                let held = self.kind(object)?;
                let owner = match held.ends_with("[]") {
                    true => "array",
                    false => held.split('<').next().unwrap_or(&held),
                };
                match stated("java", "method", &format!("{owner}.{name}"))? {
                    "@element" => element_type(&held),
                    other => Some(other.to_string()),
                }
            }
            _ => None,
        }
    }

    fn rust(&self, node: Node<'_>) -> Option<String> {
        let text = self.text(node);
        match node.kind() {
            "integer_literal" | "float_literal" => rust_suffix(text).map(str::to_string),
            "unary_expression" => {
                let held = self.kind(node.named_child(0)?)?;
                match text.chars().next()? {
                    '!' | '-' => Some(held),
                    '*' => held.strip_prefix('&').map(str::to_string),
                    _ => None,
                }
            }
            "type_cast_expression" => Some(self.field(node, "type").to_string()),
            "tuple_expression" => {
                let kinds = named(node).into_iter().map(|one| self.kind(one));
                let kinds: Option<Vec<String>> = kinds.collect();
                Some(format!("({})", kinds?.join(", ")))
            }
            "reference_expression" => {
                let value = node.child_by_field_name("value")?;
                let parts = named(value);
                let ranged = value.kind() == "index_expression"
                    && parts
                        .get(1)
                        .is_some_and(|at| at.kind() == "range_expression");
                if !ranged {
                    let held = self.kind(value)?;
                    return match text.starts_with("&mut") {
                        true => Some(format!("&mut {held}")),
                        false => Some(format!("&{held}")),
                    };
                }
                let held = self.kind(*parts.first()?)?;
                let held = held.trim_start_matches('&');
                match held {
                    "String" | "str" => Some("&str".to_string()),
                    _ => element_type(held).map(|element| format!("&[{element}]")),
                }
            }
            "index_expression" => {
                let parts = named(node);
                let (base, at) = (*parts.first()?, *parts.get(1)?);
                if at.kind() == "range_expression" {
                    return None;
                }
                let held = self.kind(base)?;
                match held.trim_start_matches('&') {
                    "String" | "str" => None,
                    held => element_type(held),
                }
            }
            "macro_invocation" => {
                (self.field(node, "macro") == "format").then(|| "String".to_string())
            }
            "call_expression" => {
                let function = node.child_by_field_name("function")?;
                let given = named(node.child_by_field_name("arguments")?);
                let called = self.text(function);
                if function.kind() == "identifier" {
                    let wraps = called == "Some" && self.free("Some");
                    let inner = given.first().filter(|_| wraps);
                    return Some(format!("Option<{}>", self.kind(*inner?)?));
                }
                if function.kind() != "field_expression" {
                    let makes = ["::new", "::with_capacity", "::default"];
                    let made = makes.iter().find_map(|make| called.strip_suffix(*make))?;
                    let (path, filled) = made.split_once("::<")?;
                    let name = path.rsplit("::").next()?;
                    return Some(format!("{name}<{filled}"));
                }
                let held = self.kind(function.child_by_field_name("value")?)?;
                let field = self.field(function, "field");
                let owned = held.trim_start_matches('&').trim_start_matches("mut ");
                let plain = owned.split('<').next().unwrap_or(owned);
                let owner = match plain {
                    _ if RUST_WHOLE.contains(&plain) => "whole",
                    _ if RUST_REAL.contains(&plain) => "real",
                    other => other,
                };
                match (field, held.starts_with('&')) {
                    ("to_string", _) => return Some("String".to_string()),
                    ("clone", false) => return Some(held.clone()),
                    _ => {}
                }
                match stated("rs", "method", &format!("{owner}.{field}"))? {
                    "@self" => Some(owned.to_string()),
                    other => Some(other.to_string()),
                }
            }
            _ => None,
        }
    }

    fn expression(&self, node: Node<'_>) -> Option<String> {
        if node.kind() == "parenthesized_expression" {
            return self.kind(node.named_child(0)?);
        }
        match self.from.language {
            Language::Python => self.python(node),
            Language::TypeScript | Language::Tsx => self.typescript(node),
            Language::Go => self.go(node),
            Language::Java => self.java(node),
            Language::Rust => self.rust(node),
            _ => None,
        }
    }

    fn walked(&self, sequence: Node<'_>, at: usize) -> Option<String> {
        match self.from.language {
            Language::Go => {
                let held = self.kind(sequence)?;
                let sides = match held.as_str() {
                    "string" => ["int".to_string(), "rune".to_string()],
                    _ if held.starts_with("map[") => {
                        let value = closed(&held)?;
                        let key = &held[4..held.len() - value.len()];
                        let key = key.trim_end().strip_suffix(']')?;
                        [key.to_string(), value.to_string()]
                    }
                    _ if held.starts_with('[') => ["int".to_string(), closed(&held)?.to_string()],
                    _ => return None,
                };
                sides.get(at).filter(|side| !side.is_empty()).cloned()
            }
            Language::Python => {
                let function = sequence.child_by_field_name("function")?;
                let given = named(sequence.child_by_field_name("arguments")?);
                match (function.kind(), at) {
                    ("identifier", 0) | ("identifier", 1) => {
                        let counts = self.text(function) == "enumerate" && self.free("enumerate");
                        match (counts, at) {
                            (true, 0) => Some("int".to_string()),
                            (true, _) => self.item(*given.first()?, false, 0),
                            _ => None,
                        }
                    }
                    ("attribute", 0) | ("attribute", 1) => {
                        let object = function.child_by_field_name("object")?;
                        let pairs = self.field(function, "attribute") == "items";
                        pairs.then(|| self.item(object, at == 1, 0)).flatten()
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn assigned(&self, value: Node<'_>, at: usize, count: usize) -> Option<Inferred> {
        let value = match value.kind() == "expression_list" && value.named_child_count() == 1 {
            true => value.named_child(0)?,
            false => value,
        };
        let items = named(value);
        if WRITTEN.contains(&value.kind()) && items.len() == count {
            return self.found(*items.get(at)?);
        }
        let whole = self.found(value)?;
        let pair =
            self.from.language == Language::Go && count == 2 && value.kind() == "index_expression";
        let kind = match (pair, at) {
            (true, 0) => whole.ty.clone(),
            (true, _) => "bool".to_string(),
            _ => match whole
                .ty
                .strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
            {
                Some(inside) => {
                    let parts = split_top(inside);
                    (parts.len() == count).then(|| parts[at].to_string())?
                }
                None => whole.ty.strip_suffix("[]")?.to_string(),
            },
        };
        Some(Inferred { ty: kind, ..whole })
    }
}

fn closed_line(rest: &str) -> Option<&str> {
    let at = rest.find(']')?;
    Some(rest[at + 1..].trim_start())
}

pub(super) fn expression(
    index: &Index,
    from: &Symbol,
    source: &str,
    node: Node<'_>,
    depth: usize,
) -> Option<String> {
    let reading = Reading {
        index,
        from,
        source,
        depth,
    };
    reading.expression(node)
}

pub(super) fn element(
    index: &Index,
    from: &Symbol,
    source: &str,
    sequence: Node<'_>,
    depth: usize,
) -> Option<String> {
    let reading = Reading {
        index,
        from,
        source,
        depth,
    };
    match from.language {
        Language::Python => reading.item(sequence, false, 0),
        Language::TypeScript | Language::Tsx => {
            reading.kind(sequence).filter(|kind| kind == "string")
        }
        _ => None,
    }
}

pub(super) fn parted(
    index: &Index,
    from: &Symbol,
    root: Node<'_>,
    source: &str,
    depth: usize,
) -> Option<Option<Inferred>> {
    let reading = Reading {
        index,
        from,
        source,
        depth,
    };
    let name = from.name_span;
    let node = root.descendant_for_byte_range(name.start, name.end)?;
    let pattern = node
        .parent()
        .filter(|outer| PATTERNS.contains(&outer.kind()))?;
    let holder = pattern.parent()?;
    let names = named(pattern);
    let walks = ["range_clause", "for_statement", "for_in_clause"].contains(&holder.kind());
    let alone = names.len() < 2;
    if alone && !(walks && from.language == Language::Go) {
        return None;
    }
    let Some(at) = names.iter().position(|one| Span::from(*one) == name) else {
        return Some(None);
    };
    let left = ["left", "name", "pattern"]
        .iter()
        .find_map(|field| holder.child_by_field_name(field));
    let right = ["right", "value"]
        .iter()
        .find_map(|field| holder.child_by_field_name(field));
    let (Some(left), Some(right)) = (left, right) else {
        return Some(None);
    };
    if left != pattern {
        return Some(None);
    }
    if !walks {
        return Some(reading.assigned(right, at, names.len()));
    }
    let kind = reading.walked(right, at);
    Some(kind.map(|ty| Inferred {
        ty,
        basis: Basis::ElementOfIterable,
        from: None,
    }))
}
