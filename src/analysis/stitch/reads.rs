use crate::lang::Language;
use crate::parse::Parsed;
use std::collections::BTreeMap;
use tree_sitter::Node;

const WRITTEN: [&str; 5] = [
    "string",
    "template_string",
    "interpreted_string_literal",
    "raw_string_literal",
    "string_literal",
];
const PYTHON: [&str; 3] = ["os.getenv", "os.environ.get", "os.environ.pop"];
const PYTHON_HELD: [&str; 5] = [
    "os",
    "os.environ",
    "os.getenv",
    "os.environ.get",
    "os.environ.pop",
];
const GO: [&str; 3] = ["os.Getenv", "os.LookupEnv", "syscall.Getenv"];
const RUST: [&str; 2] = ["std::env::var", "std::env::var_os"];
const JAVA: [&str; 3] = [
    "System.getenv",
    "System.getenv().get",
    "System.getenv().getOrDefault",
];
const JAVA_STATIC: [&str; 2] = [
    "importstaticjava.lang.System.getenv;",
    "importstaticjava.lang.System.*;",
];
const NODE: [&str; 6] = [
    "process",
    "require(\"process\")",
    "require('process')",
    "require(\"node:process\")",
    "require('node:process')",
    "globalThis.process",
];
const PACKAGES: [&str; 2] = ["process", "node:process"];
const STORES: [&str; 4] = [
    "assignment",
    "augmented_assignment",
    "assignment_expression",
    "augmented_assignment_expression",
];

pub(super) fn follows(language: Language) -> bool {
    matches!(
        language,
        Language::Python
            | Language::TypeScript
            | Language::Tsx
            | Language::Go
            | Language::Java
            | Language::Rust
    )
}

pub(super) fn named(language: Language, source: &str, parsed: &Parsed) -> Vec<(usize, String)> {
    let mut nodes = Vec::new();
    gather(parsed.root(), &mut nodes);
    let mut file = File {
        language,
        source,
        names: BTreeMap::new(),
        texts: BTreeMap::new(),
    };
    for node in &nodes {
        file.learn(*node);
    }
    let mut found = Vec::new();
    for node in &nodes {
        let at = node.start_byte();
        found.extend(file.read(*node).into_iter().map(|name| (at, name)));
    }
    found
}

fn gather<'t>(node: Node<'t>, into: &mut Vec<Node<'t>>) {
    into.push(node);
    for at in 0..node.child_count() {
        if let Some(child) = node.child(at) {
            gather(child, into);
        }
    }
}

fn inner(node: Node<'_>) -> Vec<Node<'_>> {
    (0..node.named_child_count())
        .filter_map(|at| node.named_child(at))
        .collect()
}

fn fields<'t>(node: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children_by_field_name(name, &mut cursor).collect()
}

fn plain(name: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
    !name.is_empty() && name.chars().all(fits)
}

fn spread(before: &str, text: &str, into: &mut Vec<(String, String)>) {
    if let Some((head, rest)) = text.split_once('{') {
        let within = rest.strip_suffix('}').unwrap_or(rest);
        let before = format!("{before}{head}");
        let (mut depth, mut start) = (0usize, 0usize);
        for (at, c) in within.char_indices().chain([(within.len(), ',')]) {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    spread(&before, &within[start..at], into);
                    start = at + 1;
                }
                _ => {}
            }
        }
        return;
    }
    if text.is_empty() {
        return;
    }
    let (path, local) = text.split_once('@').unwrap_or((text, ""));
    let path = format!("{before}{path}");
    let path = path.strip_suffix("::self").unwrap_or(&path);
    let last = path.rsplit("::").next().unwrap_or(path);
    let local = if local.is_empty() { last } else { local };
    into.push((path.to_owned(), local.to_owned()));
}

struct File<'a> {
    language: Language,
    source: &'a str,
    names: BTreeMap<String, String>,
    texts: BTreeMap<String, Option<String>>,
}

impl<'a> File<'a> {
    fn text(&self, node: Node<'_>) -> &'a str {
        &self.source[node.byte_range()]
    }

    fn squeezed(&self, node: Node<'_>) -> String {
        let text: String = self.text(node).split_whitespace().collect();
        text.replace("?.", ".")
    }

    fn full(&self, node: Node<'_>) -> String {
        let text = self.squeezed(node);
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let end = text.find(|c: char| !word(c)).unwrap_or(text.len());
        match self.names.get(&text[..end]) {
            Some(whole) => format!("{whole}{}", &text[end..]),
            None => text,
        }
    }

    fn whole(&self, node: Option<Node<'_>>) -> String {
        node.map(|node| self.full(node)).unwrap_or_default()
    }

    fn written(&self, node: Node<'_>) -> Option<String> {
        let text = self.text(node);
        let quote = text.chars().next().filter(|c| "\"'`".contains(*c))?;
        let within = text.strip_prefix(quote)?.strip_suffix(quote)?;
        (WRITTEN.contains(&node.kind()) && plain(within)).then(|| within.to_owned())
    }

    fn name(&self, node: Option<Node<'_>>) -> Option<String> {
        let node = node?;
        match node.kind() {
            "parenthesized_expression" | "reference_expression" => self.name(node.named_child(0)),
            "identifier" => self.texts.get(self.text(node)).cloned().flatten(),
            _ => self.written(node),
        }
    }

    fn keep(&mut self, name: Node<'_>, text: Option<String>) {
        let name = self.text(name).to_owned();
        let text = match self.texts.contains_key(&name) {
            true => None,
            false => text,
        };
        self.texts.insert(name, text);
    }

    fn spoil(&mut self, node: Option<Node<'_>>) {
        let Some(node) = node else { return };
        match node.kind() {
            "identifier" => self.keep(node, None),
            "pattern_list" | "tuple_pattern" | "expression_list" | "list_pattern" => {
                inner(node)
                    .into_iter()
                    .for_each(|one| self.spoil(Some(one)));
            }
            _ => {}
        }
    }

    fn stored(&self, node: Node<'_>) -> bool {
        node.parent().is_some_and(|parent| {
            let left = parent.child_by_field_name("left");
            let target = left.is_some_and(|left| left.id() == node.id());
            parent.kind() == "delete_statement" || (STORES.contains(&parent.kind()) && target)
        })
    }

    fn learn(&mut self, node: Node<'_>) {
        match self.language {
            Language::Python => self.learn_python(node),
            Language::TypeScript | Language::Tsx => self.learn_typescript(node),
            Language::Go => self.learn_go(node),
            Language::Java => self.learn_java(node),
            Language::Rust => self.learn_rust(node),
            _ => {}
        }
    }

    fn read(&self, node: Node<'_>) -> Vec<String> {
        let field = |name: &str| node.child_by_field_name(name);
        let first = || field("arguments").and_then(|given| given.named_child(0));
        let one = |name: Option<String>| name.into_iter().collect::<Vec<_>>();
        let called = self.whole(field("function"));
        match (self.language, node.kind()) {
            (Language::Python, "call") if PYTHON.contains(&called.as_str()) => {
                one(self.name(first()))
            }
            (Language::Python, "subscript") if !self.stored(node) => {
                let environment = self.whole(field("value")) == "os.environ";
                one(self.name(field("subscript")).filter(|_| environment))
            }
            (Language::TypeScript | Language::Tsx, kind) => self.read_typescript(node, kind),
            (Language::Go, "call_expression") if GO.contains(&called.as_str()) => {
                one(self.name(first()))
            }
            (Language::Rust, "call_expression") if RUST.contains(&called.as_str()) => {
                one(self.name(first()))
            }
            (Language::Java, "method_invocation") => {
                let method = field("name").map(|name| self.text(name));
                let method = method.unwrap_or_default();
                let target = match field("object") {
                    Some(object) => format!("{}.{method}", self.full(object)),
                    None => self.whole(field("name")),
                };
                one(self
                    .name(first())
                    .filter(|_| JAVA.contains(&target.as_str())))
            }
            _ => Vec::new(),
        }
    }

    fn read_typescript(&self, node: Node<'_>, kind: &str) -> Vec<String> {
        let field = |name: &str| node.child_by_field_name(name);
        let environment = |name: &str| self.whole(field(name)) == "process.env";
        match kind {
            "member_expression" if environment("object") && !self.stored(node) => field("property")
                .filter(|property| property.kind() == "property_identifier")
                .map(|property| self.text(property).to_owned())
                .filter(|name| plain(name))
                .into_iter()
                .collect(),
            "subscript_expression" if environment("object") && !self.stored(node) => {
                self.name(field("index")).into_iter().collect()
            }
            "variable_declarator" if environment("value") => field("name")
                .filter(|name| name.kind() == "object_pattern")
                .map(|pattern| self.picked(pattern))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn picked(&self, pattern: Node<'_>) -> Vec<String> {
        let mut names = Vec::new();
        for part in inner(pattern) {
            let key = match part.kind() {
                "pair_pattern" => part.child_by_field_name("key"),
                "object_assignment_pattern" => part.child_by_field_name("left"),
                "shorthand_property_identifier_pattern" => Some(part),
                _ => None,
            };
            let Some(key) = key else { continue };
            let name = match key.kind() {
                "string" => self.written(key),
                "property_identifier" | "shorthand_property_identifier_pattern" => {
                    Some(self.text(key).to_owned())
                }
                _ => None,
            };
            names.extend(name.filter(|name| plain(name)));
        }
        names
    }

    fn learn_python(&mut self, node: Node<'_>) {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "assignment" => {
                let (Some(left), right) = (field("left"), field("right")) else {
                    return;
                };
                let whole = self.whole(right);
                if left.kind() == "identifier" && PYTHON_HELD.contains(&whole.as_str()) {
                    self.names.insert(self.text(left).to_owned(), whole);
                } else if left.kind() == "identifier" {
                    let text = right.and_then(|right| self.written(right));
                    self.keep(left, text);
                } else {
                    self.spoil(Some(left));
                }
            }
            "augmented_assignment" | "for_statement" | "for_in_clause" => {
                self.spoil(field("left"));
            }
            "named_expression" | "default_parameter" | "typed_default_parameter" => {
                self.spoil(field("name"));
            }
            "typed_parameter" => self.spoil(node.named_child(0)),
            "parameters" | "lambda_parameters" => {
                inner(node)
                    .into_iter()
                    .for_each(|one| self.spoil(Some(one)));
            }
            "import_statement" => {
                for one in inner(node) {
                    let (name, alias) = (
                        one.child_by_field_name("name"),
                        one.child_by_field_name("alias"),
                    );
                    if let (Some(name), Some(alias)) = (name, alias) {
                        let (alias, name) = (self.text(alias), self.text(name));
                        self.names.insert(alias.to_owned(), name.to_owned());
                    }
                }
            }
            "import_from_statement" => {
                let Some(module) = field("module_name") else {
                    return;
                };
                if self.text(module) != "os" {
                    return;
                }
                for one in fields(node, "name") {
                    let name = one.child_by_field_name("name").unwrap_or(one);
                    let alias = one.child_by_field_name("alias").unwrap_or(name);
                    let whole = format!("os.{}", self.text(name));
                    self.names.insert(self.text(alias).to_owned(), whole);
                }
            }
            _ => {}
        }
    }

    fn learn_typescript(&mut self, node: Node<'_>) {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "variable_declarator" => {
                let (Some(name), value) = (field("name"), field("value")) else {
                    return;
                };
                let whole = self.whole(value);
                let process = NODE.contains(&whole.as_str());
                if name.kind() == "identifier" && (process || whole == "process.env") {
                    let whole = if process { "process".to_owned() } else { whole };
                    self.names.insert(self.text(name).to_owned(), whole);
                } else if name.kind() == "identifier" {
                    let text = value.and_then(|value| self.written(value));
                    self.keep(name, text);
                } else if name.kind() == "object_pattern" && process {
                    self.environment(name, "key", "value");
                }
            }
            "import_statement" => {
                let source = field("source").map(|source| self.text(source));
                let source = source.unwrap_or_default().trim_matches(['"', '\'']);
                if !PACKAGES.contains(&source) {
                    return;
                }
                let mut parts = Vec::new();
                gather(node, &mut parts);
                for part in parts {
                    let held = part.named_child(0).filter(|one| one.kind() == "identifier");
                    match (part.kind(), held) {
                        ("import_clause" | "namespace_import", Some(held)) => {
                            let held = self.text(held).to_owned();
                            self.names.insert(held, "process".to_owned());
                        }
                        ("named_imports", _) => self.environment(part, "name", "alias"),
                        _ => {}
                    }
                }
            }
            "required_parameter" | "optional_parameter" => self.spoil(field("pattern")),
            "arrow_function" => self.spoil(field("parameter")),
            "assignment_expression" | "augmented_assignment_expression" => {
                self.spoil(field("left"));
            }
            _ => {}
        }
    }

    fn environment(&mut self, list: Node<'_>, from: &str, to: &str) {
        for part in inner(list) {
            let from = part.child_by_field_name(from).unwrap_or(part);
            let to = part.child_by_field_name(to).unwrap_or(from);
            if self.text(from) == "env" {
                let to = self.text(to).to_owned();
                self.names.insert(to, "process.env".to_owned());
            }
        }
    }

    fn learn_go(&mut self, node: Node<'_>) {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "import_spec" => {
                let path = field("path").and_then(|path| self.written(path));
                if let (Some(name), Some(path)) = (field("name"), path) {
                    self.names.insert(self.text(name).to_owned(), path);
                }
            }
            "const_spec" | "var_spec" => {
                let names = fields(node, "name");
                let values = field("value").map(inner).unwrap_or_default();
                let text = match (names.len(), values.as_slice()) {
                    (1, [value]) => self.written(*value),
                    _ => None,
                };
                for name in names {
                    self.keep(name, text.clone());
                }
            }
            "parameter_declaration" => {
                for name in fields(node, "name") {
                    self.keep(name, None);
                }
            }
            "short_var_declaration" => {
                let names = field("left").map(inner).unwrap_or_default();
                let values = field("right").map(inner).unwrap_or_default();
                let text = match (names.len(), values.as_slice()) {
                    (1, [value]) => self.written(*value),
                    _ => None,
                };
                for name in names {
                    if name.kind() == "identifier" {
                        self.keep(name, text.clone());
                    }
                }
            }
            "assignment_statement" | "range_clause" => self.spoil(field("left")),
            _ => {}
        }
    }

    fn learn_java(&mut self, node: Node<'_>) {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "variable_declarator" => {
                let (Some(name), value) = (field("name"), field("value")) else {
                    return;
                };
                if self.whole(value) == "System.getenv()" {
                    let whole = "System.getenv()".to_owned();
                    self.names.insert(self.text(name).to_owned(), whole);
                } else {
                    let text = value.and_then(|value| self.written(value));
                    self.keep(name, text);
                }
            }
            "formal_parameter" | "enhanced_for_statement" => self.spoil(field("name")),
            "assignment_expression" => self.spoil(field("left")),
            "import_declaration" if JAVA_STATIC.contains(&self.squeezed(node).as_str()) => {
                self.names
                    .insert("getenv".to_owned(), "System.getenv".to_owned());
            }
            _ => {}
        }
    }

    fn learn_rust(&mut self, node: Node<'_>) {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "use_declaration" => {
                let Some(argument) = field("argument") else {
                    return;
                };
                let words: Vec<&str> = self.text(argument).split_whitespace().collect();
                let text = words.join(" ").replace(" as ", "@").replace(' ', "");
                let mut found = Vec::new();
                spread("", &text, &mut found);
                for (path, local) in found {
                    if path == "std::env" || path.starts_with("std::env::") {
                        self.names.insert(local, path);
                    }
                }
            }
            "const_item" | "static_item" => {
                let text = field("value").and_then(|value| self.written(value));
                if let Some(name) = field("name") {
                    self.keep(name, text);
                }
            }
            "let_declaration" => {
                let changes = (0..node.child_count())
                    .filter_map(|at| node.child(at))
                    .any(|part| part.kind() == "mutable_specifier");
                let text = field("value").and_then(|value| self.written(value));
                if let Some(name) = field("pattern").filter(|one| one.kind() == "identifier") {
                    self.keep(name, text.filter(|_| !changes));
                }
            }
            "parameter" | "for_expression" => self.spoil(field("pattern")),
            "assignment_expression" | "compound_assignment_expr" => self.spoil(field("left")),
            _ => {}
        }
    }
}
