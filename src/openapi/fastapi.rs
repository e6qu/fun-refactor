use super::{operation_suffix, relative, Baseline};
use crate::lang::Language;
use crate::parse::{Parsed, Parsers};
use crate::transpile::nextjs;
use anyhow::Result;
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];
const MANY: &[&str] = &[
    "list",
    "List",
    "set",
    "Set",
    "frozenset",
    "FrozenSet",
    "tuple",
    "Tuple",
    "Sequence",
];
const KEYED: &[&str] = &["dict", "Dict", "Mapping"];
const PASSED_IN: &[&str] = &[
    "Request",
    "Response",
    "WebSocket",
    "BackgroundTasks",
    "HTTPConnection",
    "SecurityScopes",
];
const SINGLE: &[&str] = &[
    "Any",
    "UUID",
    "datetime",
    "date",
    "time",
    "timedelta",
    "Decimal",
    "Literal",
    "EmailStr",
    "AnyUrl",
    "HttpUrl",
    "Path",
];
const DEPTH: usize = 6;
const JSON: &str = "application/json";
const FORM: &str = "application/x-www-form-urlencoded";
const PARTS: &str = "multipart/form-data";
const BYTES: &str = "application/octet-stream";

struct File {
    path: PathBuf,
    source: String,
    parsed: Parsed,
    imports: BTreeMap<String, (String, String)>,
}

struct Held {
    name: String,
    file: usize,
    from: usize,
    to: usize,
}

struct Project {
    files: Vec<File>,
    held: RefCell<Vec<Held>>,
}

fn last_segment(written: &str) -> &str {
    written.rsplit('.').next().unwrap_or(written).trim()
}

fn split_top(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (at, c) in text.char_indices() {
        match quote {
            Some(open) => {
                if c == open {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '[' | '(' | '{' => depth += 1,
                ']' | ')' | '}' => depth = depth.saturating_sub(1),
                _ if c == separator && depth == 0 => {
                    parts.push(&text[start..at]);
                    start = at + c.len_utf8();
                }
                _ => {}
            },
        }
    }
    parts.push(&text[start..]);
    parts
}

fn headed(written: &str) -> (&str, Vec<&str>) {
    let written = written.trim();
    match (written.find('['), written.ends_with(']')) {
        (Some(open), true) => {
            let inside = &written[open + 1..written.len() - 1];
            let inner = split_top(inside, ',');
            let inner = inner.into_iter().map(str::trim);
            (
                written[..open].trim(),
                inner.filter(|part| !part.is_empty()).collect(),
            )
        }
        _ => (written, Vec::new()),
    }
}

#[derive(Default)]
struct Stated {
    kinds: Vec<String>,
    marks: Vec<String>,
    nullable: bool,
}

fn stated(annotation: &str) -> Stated {
    let mut found = Stated::default();
    open(annotation, &mut found);
    found
}

fn open(written: &str, found: &mut Stated) {
    let written = written.trim();
    let written = match written.chars().next() {
        Some(quote @ ('"' | '\'')) => written.trim_matches(quote),
        _ => written,
    };
    for part in split_top(written, '|') {
        let part = part.trim();
        if part == "None" {
            found.nullable = true;
            continue;
        }
        if part.is_empty() {
            continue;
        }
        let (head, inner) = headed(part);
        match (last_segment(head), inner.split_first()) {
            ("Optional", Some((first, _))) => {
                found.nullable = true;
                open(first, found);
            }
            ("Union", Some(_)) => inner.iter().for_each(|one| open(one, found)),
            ("Annotated", Some((first, marks))) => {
                open(first, found);
                found
                    .marks
                    .extend(marks.iter().map(|mark| mark.to_string()));
            }
            _ => found.kinds.push(part.to_string()),
        }
    }
}

struct Mark {
    name: String,
    plain: Vec<String>,
    named: BTreeMap<String, String>,
}

impl Mark {
    fn read(written: &str) -> Option<Mark> {
        let written = written.trim();
        let open = written.find('(')?;
        let inside = written.strip_suffix(')')?.get(open + 1..)?;
        let name = last_segment(&written[..open]).to_string();
        let places = [
            "Query", "Header", "Cookie", "Path", "Body", "Form", "File", "Depends", "Security",
            "Field",
        ];
        if !places.contains(&name.as_str()) {
            return None;
        }
        let mut mark = Mark {
            name,
            plain: Vec::new(),
            named: BTreeMap::new(),
        };
        for part in split_top(inside, ',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let keyed = part.split_once('=').filter(|(key, value)| {
                let word = |c: char| c.is_alphanumeric() || c == '_';
                !key.trim().is_empty() && key.trim().chars().all(word) && !value.starts_with('=')
            });
            match keyed {
                Some((key, value)) => {
                    let key = key.trim().to_string();
                    mark.named.insert(key, value.trim().to_string());
                }
                None => mark.plain.push(part.to_string()),
            }
        }
        Some(mark)
    }

    fn defaults(&self) -> bool {
        let given = self.plain.first().or_else(|| self.named.get("default"));
        match given {
            Some(value) => value != "...",
            None => self.named.contains_key("default_factory"),
        }
    }

    fn text(&self, key: &str) -> Option<String> {
        self.named.get(key).and_then(|value| super::unquoted(value))
    }
}

impl Project {
    fn read(parsers: &Parsers, files: &[PathBuf], root: &Path, notes: &mut Vec<String>) -> Self {
        let mut found = Vec::new();
        for path in files {
            if crate::lang::detect(path) != Some(Language::Python) {
                continue;
            }
            let Ok(source) = crate::vfs::read_to_string(path) else {
                continue;
            };
            let Ok(parsed) = parsers.parse(Language::Python, &source) else {
                continue;
            };
            if parsed.has_errors() {
                notes.push(format!(
                    "{}: does not parse cleanly, so what it declares is a guess",
                    relative(root, path)
                ));
                continue;
            }
            let imports = imports_of(parsed.root(), &source);
            found.push(File {
                path: path.clone(),
                source,
                parsed,
                imports,
            });
        }
        Project {
            files: found,
            held: RefCell::new(Vec::new()),
        }
    }

    fn text(&self, at: usize, node: Node<'_>) -> &str {
        node.utf8_text(self.files[at].source.as_bytes())
            .unwrap_or("")
    }

    fn field(&self, at: usize, node: Node<'_>, name: &str) -> &str {
        match node.child_by_field_name(name) {
            Some(child) => self.text(at, child),
            None => "",
        }
    }

    fn top_level(&self, at: usize) -> Vec<Node<'_>> {
        let root = self.files[at].parsed.root();
        let mut cursor = root.walk();
        root.named_children(&mut cursor).map(unwrapped).collect()
    }

    fn module(&self, from: usize, stem: &str) -> Option<usize> {
        let named = |file: &File| {
            let own = file.path.file_stem().and_then(|name| name.to_str());
            let folder = file.path.parent().and_then(|dir| dir.file_name());
            match own {
                Some("__init__") => folder.and_then(|name| name.to_str()) == Some(stem),
                own => own == Some(stem),
            }
        };
        let beside = self.files[from].path.parent();
        let all = 0..self.files.len();
        let fits: Vec<usize> = all.filter(|at| named(&self.files[*at])).collect();
        let near = fits
            .iter()
            .find(|at| self.files[**at].path.parent() == beside);
        near.or(fits.first()).copied()
    }

    fn resolve(&self, at: usize, written: &str, depth: usize) -> Option<(usize, String)> {
        if depth >= DEPTH {
            return None;
        }
        let written = written.trim();
        let imports = &self.files[at].imports;
        match written.rsplit_once('.') {
            Some((module, name)) => {
                let local = last_segment(module);
                let stem = match imports.get(local) {
                    Some((from, original)) if original.is_empty() => from.as_str(),
                    Some((_, original)) => original.as_str(),
                    None => local,
                };
                let there = self.module(at, stem)?;
                self.resolve(there, name, depth + 1)
            }
            None => match imports.get(written) {
                Some((from, original)) if !original.is_empty() => {
                    let there = self.module(at, from)?;
                    self.resolve(there, original, depth + 1)
                }
                _ => Some((at, written.to_string())),
            },
        }
    }

    fn defined(&self, at: usize, written: &str, kind: &str) -> Option<(usize, Node<'_>)> {
        let (there, name) = self.resolve(at, written, 0)?;
        let all = self.top_level(there).into_iter();
        let mut fits =
            all.filter(|node| node.kind() == kind && self.field(there, *node, "name") == name);
        fits.next().map(|node| (there, node))
    }

    fn constant(&self, at: usize, written: &str, depth: usize) -> Option<String> {
        let (there, name) = self.resolve(at, written, 0)?;
        let assigned: Vec<Node<'_>> = self
            .top_level(there)
            .into_iter()
            .filter(|node| node.kind() == "assignment" && self.field(there, *node, "left") == name)
            .collect();
        match assigned.as_slice() {
            [only] => self.value(there, only.child_by_field_name("right")?, depth + 1),
            _ => None,
        }
    }

    fn held(&self, name: &str) -> Option<(usize, Node<'_>)> {
        let all = self.held.borrow();
        let one = all.iter().find(|one| one.name == name)?;
        let root = self.files[one.file].parsed.root();
        let node = root.descendant_for_byte_range(one.from, one.to)?;
        Some((one.file, node))
    }

    fn rounds(&self, at: usize, call: Node<'_>) -> Option<Vec<Vec<Held>>> {
        let mut outer = call.parent();
        let stops = ["function_definition", "class_definition", "for_statement"];
        while let Some(node) = outer.filter(|node| !stops.contains(&node.kind())) {
            outer = node.parent();
        }
        let Some(lap) = outer.filter(|node| node.kind() == "for_statement") else {
            return Some(vec![Vec::new()]);
        };
        let left = lap.child_by_field_name("left")?;
        let mut cursor = left.walk();
        let names: Vec<Node<'_>> = match left.kind() {
            "identifier" => vec![left],
            "pattern_list" | "tuple_pattern" => left.named_children(&mut cursor).collect(),
            _ => return None,
        };
        if names.iter().any(|name| name.kind() != "identifier") {
            return None;
        }
        let several = left.kind() != "identifier";
        let right = lap.child_by_field_name("right")?;
        let (there, listed) = match right.kind() {
            "identifier" | "attribute" => {
                let (there, name) = self.resolve(at, self.text(at, right), 0)?;
                let all = self.top_level(there).into_iter();
                let mut assigned = all.filter(|node| {
                    node.kind() == "assignment" && self.field(there, *node, "left") == name
                });
                let only = assigned.next().filter(|_| assigned.next().is_none())?;
                (there, only.child_by_field_name("right")?)
            }
            _ => (at, right),
        };
        if !["list", "tuple"].contains(&listed.kind()) {
            return None;
        }
        let mut cursor = listed.walk();
        let items: Vec<Node<'_>> = listed.named_children(&mut cursor).collect();
        let mut rounds = Vec::new();
        for item in items {
            let mut cursor = item.walk();
            let parts: Vec<Node<'_>> = match several {
                true if ["list", "tuple"].contains(&item.kind()) => {
                    item.named_children(&mut cursor).collect()
                }
                true => return None,
                false => vec![item],
            };
            if parts.len() != names.len() {
                return None;
            }
            let held = names.iter().zip(parts).map(|(name, part)| Held {
                name: self.text(at, *name).to_string(),
                file: there,
                from: part.start_byte(),
                to: part.end_byte(),
            });
            rounds.push(held.collect());
        }
        Some(rounds)
    }

    fn value(&self, at: usize, node: Node<'_>, depth: usize) -> Option<String> {
        if depth >= DEPTH {
            return None;
        }
        let mut cursor = node.walk();
        match node.kind() {
            "string" => {
                let parts: Vec<Node<'_>> = node.children(&mut cursor).collect();
                let inside = ["string_content", "interpolation", "escape_sequence"];
                if !parts.iter().any(|part| inside.contains(&part.kind())) {
                    return super::unquoted(self.text(at, node));
                }
                let start = parts.first().map(|part| self.text(at, *part))?;
                let formatted = start.to_lowercase().contains('f');
                if start.to_lowercase().contains('b') {
                    return None;
                }
                let mut out = String::new();
                for part in parts {
                    match part.kind() {
                        "string_content" => {
                            let text = self.text(at, part);
                            let doubled = formatted && (text.contains("{{") || text.contains("}}"));
                            if text.contains('\\') || doubled {
                                return None;
                            }
                            out.push_str(text);
                        }
                        "interpolation" => {
                            if part.named_child_count() != 1 {
                                return None;
                            }
                            let inner = part.child_by_field_name("expression")?;
                            out.push_str(&self.value(at, inner, depth + 1)?);
                        }
                        "escape_sequence" => return None,
                        _ => {}
                    }
                }
                Some(out)
            }
            "concatenated_string" => {
                let parts: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                let read = parts.into_iter().map(|part| self.value(at, part, depth));
                read.collect::<Option<Vec<String>>>()
                    .map(|all| all.concat())
            }
            "binary_operator" if self.field(at, node, "operator") == "+" => {
                let left = self.value(at, node.child_by_field_name("left")?, depth)?;
                let right = self.value(at, node.child_by_field_name("right")?, depth)?;
                Some(left + &right)
            }
            "parenthesized_expression" => self.value(at, node.named_child(0)?, depth),
            "integer" => {
                let text = self.text(at, node);
                text.chars()
                    .all(|c| c.is_ascii_digit())
                    .then(|| text.to_string())
            }
            "identifier" | "attribute" => match self.held(self.text(at, node)) {
                Some((there, held)) => self.value(there, held, depth + 1),
                None => self.constant(at, self.text(at, node), depth),
            },
            "call" => {
                let arguments = node.child_by_field_name("arguments")?;
                let called = self.field(at, node, "function");
                let (there, function) = self.defined(at, called, "function_definition")?;
                let wrapped = function.parent().map(|outer| outer.kind());
                let body = function.child_by_field_name("body")?;
                let only = body.named_child(0)?;
                let plain = arguments.named_child_count() == 0
                    && wrapped != Some("decorated_definition")
                    && body.named_child_count() == 1
                    && only.kind() == "return_statement";
                match plain {
                    true => self.value(there, only.named_child(0)?, depth + 1),
                    false => None,
                }
            }
            _ => None,
        }
    }

    fn argument<'a>(&self, at: usize, call: Node<'a>, name: &str) -> Option<Node<'a>> {
        let arguments = call.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let all: Vec<Node<'a>> = arguments.named_children(&mut cursor).collect();
        let keyed = |one: &Node<'a>| {
            one.kind() == "keyword_argument" && self.field(at, *one, "name") == name
        };
        let found = all.into_iter().find(keyed)?;
        found.child_by_field_name("value")
    }

    fn placed<'a>(&self, call: Node<'a>, place: u32) -> Option<Node<'a>> {
        let arguments = call.child_by_field_name("arguments")?;
        let found = arguments.named_child(place)?;
        (found.kind() != "keyword_argument").then_some(found)
    }

    fn needs(&self, at: usize, call: Node<'_>) -> Vec<(usize, String)> {
        let Some(list) = self.argument(at, call, "dependencies") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        let items: Vec<Node<'_>> = list.named_children(&mut cursor).collect();
        let marks = items
            .into_iter()
            .filter_map(|item| Mark::read(self.text(at, item)));
        let targets = marks.filter_map(|mark| {
            let given = mark.plain.first().cloned();
            given.or_else(|| mark.named.get("dependency").cloned())
        });
        targets.map(|target| (at, target)).collect()
    }

    fn is_model(&self, at: usize, class: Node<'_>, depth: usize) -> bool {
        if depth >= DEPTH {
            return false;
        }
        let decorated = class
            .parent()
            .filter(|outer| outer.kind() == "decorated_definition");
        let marked = |outer: Node<'_>| {
            let lines = self.text(at, outer).lines().map(str::trim_start);
            let mut above = lines.take_while(|line| line.starts_with('@'));
            above.any(|line| line.contains("dataclass"))
        };
        if decorated.is_some_and(marked) {
            return true;
        }
        self.bases(at, class).iter().any(|base| {
            let name = last_segment(base);
            if matches!(name, "BaseModel" | "TypedDict") {
                return true;
            }
            self.defined(at, base, "class_definition")
                .is_some_and(|(there, outer)| self.is_model(there, outer, depth + 1))
        })
    }

    fn bases(&self, at: usize, class: Node<'_>) -> Vec<String> {
        let Some(list) = class.child_by_field_name("superclasses") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        let all: Vec<Node<'_>> = list.named_children(&mut cursor).collect();
        let plain = all
            .into_iter()
            .filter(|base| matches!(base.kind(), "identifier" | "attribute"));
        plain.map(|base| self.text(at, base).to_string()).collect()
    }
}

fn unwrapped(node: Node<'_>) -> Node<'_> {
    match node.kind() {
        "decorated_definition" => node.child_by_field_name("definition").unwrap_or(node),
        "expression_statement" => node.named_child(0).unwrap_or(node),
        _ => node,
    }
}

fn imports_of(root: Node<'_>, source: &str) -> BTreeMap<String, (String, String)> {
    let text = |node: Node<'_>| node.utf8_text(source.as_bytes()).unwrap_or("").to_string();
    let field =
        |node: Node<'_>, name: &str| node.child_by_field_name(name).map(text).unwrap_or_default();
    let mut found = BTreeMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
        if !matches!(node.kind(), "import_from_statement" | "import_statement") {
            continue;
        }
        let module = field(node, "module_name");
        let stem = last_segment(module.trim_start_matches('.')).to_string();
        let mut names = node.walk();
        for name in node.children_by_field_name("name", &mut names) {
            let (original, local) = match name.kind() {
                "aliased_import" => (field(name, "name"), field(name, "alias")),
                _ => (text(name), text(name)),
            };
            let last = last_segment(&original).to_string();
            let origin = match node.kind() {
                "import_statement" => (last, String::new()),
                _ => (stem.clone(), last),
            };
            found.insert(local, origin);
        }
    }
    found
}

struct Router {
    prefix: String,
    needs: Vec<(usize, String)>,
}

struct Mount {
    file: usize,
    parent: String,
    child: String,
    prefix: String,
    needs: Vec<(usize, String)>,
}

#[derive(Default)]
struct Mounting {
    own: BTreeMap<(usize, String), Router>,
    mounts: Vec<Mount>,
}

type Reach = (String, Vec<(usize, String)>);

impl Mounting {
    fn read(project: &Project, root: &Path, notes: &mut Vec<String>) -> Self {
        let mut found = Mounting::default();
        for at in 0..project.files.len() {
            let mut prefix_of = |call: Node<'_>| {
                let Some(written) = project.argument(at, call, "prefix") else {
                    return String::new();
                };
                project.value(at, written, 0).unwrap_or_else(|| {
                    notes.push(format!(
                        "{}: the program computes the prefix `{}`, so its routes appear \
                         without it",
                        relative(root, &project.files[at].path),
                        project.text(at, written)
                    ));
                    String::new()
                })
            };
            let mut stack = vec![project.files[at].parsed.root()];
            while let Some(node) = stack.pop() {
                let mut cursor = node.walk();
                stack.extend(node.children(&mut cursor));
                match node.kind() {
                    "assignment" => {
                        let Some(right) = node.child_by_field_name("right") else {
                            continue;
                        };
                        let made = last_segment(project.field(at, right, "function"));
                        if right.kind() == "call" && matches!(made, "APIRouter" | "FastAPI") {
                            let key = (at, project.field(at, node, "left").to_string());
                            let router = Router {
                                prefix: prefix_of(right),
                                needs: project.needs(at, right),
                            };
                            found.own.insert(key, router);
                        }
                    }
                    "call" => {
                        let Some(function) = node.child_by_field_name("function") else {
                            continue;
                        };
                        if project.field(at, function, "attribute") != "include_router" {
                            continue;
                        }
                        let child = project.placed(node, 0).map(|first| project.text(at, first));
                        found.mounts.push(Mount {
                            file: at,
                            parent: project.field(at, function, "object").to_string(),
                            child: child.unwrap_or_default().to_string(),
                            prefix: prefix_of(node),
                            needs: project.needs(at, node),
                        });
                    }
                    _ => {}
                }
            }
        }
        found
    }

    fn reaches(&self, project: &Project, file: usize, router: &str, depth: usize) -> Vec<Reach> {
        let Some(own) = self.own.get(&(file, router.to_string())) else {
            return vec![(String::new(), Vec::new())];
        };
        let mut found = Vec::new();
        let names = |mount: &&Mount| {
            let named = project.resolve(mount.file, &mount.child, 0);
            named.is_some_and(|(there, name)| there == file && name == router)
        };
        if depth < 8 {
            for mount in self.mounts.iter().filter(names) {
                for (outer, needs) in self.reaches(project, mount.file, &mount.parent, depth + 1) {
                    let mut needs = needs;
                    needs.extend(mount.needs.iter().cloned());
                    needs.extend(own.needs.iter().cloned());
                    found.push((format!("{outer}{}{}", mount.prefix, own.prefix), needs));
                }
            }
        }
        match found.is_empty() {
            true => vec![(own.prefix.clone(), own.needs.clone())],
            false => found,
        }
    }
}

struct Taken {
    name: String,
    place: &'static str,
    required: bool,
    schema: Value,
}

struct Sent {
    name: String,
    required: bool,
    alone: bool,
    carried: &'static str,
    schema: Value,
}

struct Reading<'a> {
    project: &'a Project,
    root: &'a Path,
    in_path: Vec<String>,
    taken: Vec<Taken>,
    sent: Vec<Sent>,
    seen: BTreeSet<(usize, usize)>,
    notes: &'a mut Vec<String>,
    schemas: &'a mut Map<String, Value>,
}

impl Reading<'_> {
    fn note(&mut self, at: usize, said: String) {
        let file = relative(self.root, &self.project.files[at].path);
        let note = format!("{file}: {said}");
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn signature(&mut self, at: usize, function: Node<'_>, skip_first: bool) {
        let Some(list) = function.child_by_field_name("parameters") else {
            return;
        };
        let mut cursor = list.walk();
        let all: Vec<Node<'_>> = list.named_children(&mut cursor).collect();
        for parameter in all.into_iter().skip(usize::from(skip_first)) {
            self.parameter(at, parameter);
        }
    }

    fn parameter(&mut self, at: usize, node: Node<'_>) {
        let project = self.project;
        let name = match node.kind() {
            "identifier" => project.text(at, node),
            "typed_parameter" => match node.named_child(0) {
                Some(first) if first.kind() == "identifier" => project.text(at, first),
                _ => return,
            },
            "default_parameter" | "typed_default_parameter" => project.field(at, node, "name"),
            _ => return,
        };
        let annotation = project.field(at, node, "type");
        let default = node.child_by_field_name("value");
        let default = default.map(|value| project.text(at, value));
        if matches!(name, "self" | "cls") {
            return;
        }
        let what = stated(annotation);
        let from_default = default.and_then(Mark::read);
        let has_default = match &from_default {
            Some(mark) => mark.defaults(),
            None => default.is_some(),
        };
        let annotated: Vec<Mark> = what
            .marks
            .iter()
            .filter_map(|mark| Mark::read(mark))
            .collect();
        let mark = from_default.or_else(|| annotated.into_iter().next());
        let kind = what.kinds.first().cloned().unwrap_or_default();
        let place = mark.as_ref().map(|mark| mark.name.as_str());
        if let Some("Depends" | "Security") = place {
            let mark = mark.as_ref().expect("a place comes from a mark");
            let given = mark.plain.first().or_else(|| mark.named.get("dependency"));
            let target = given.cloned().unwrap_or(kind);
            self.dependency(at, &target);
            return;
        }
        let head = last_segment(headed(&kind).0).to_string();
        if PASSED_IN.contains(&head.as_str()) {
            return;
        }
        let schema = self.schema(at, annotation);
        let alias = mark.as_ref().and_then(|mark| mark.text("alias"));
        if self.in_path.iter().any(|part| part == name) {
            self.take(name.to_string(), "path", true, schema);
            return;
        }
        let uploads = what.kinds.iter().any(|kind| uploaded(kind));
        if uploads || matches!(place, Some("Form" | "File")) {
            let carried = match uploads || place == Some("File") {
                true => PARTS,
                false => FORM,
            };
            let alone = !uploads && self.modelled(at, &what);
            self.sent.push(Sent {
                name: alias.unwrap_or(name.to_string()),
                required: !has_default,
                alone,
                carried,
                schema,
            });
            return;
        }
        match place {
            Some("Query") => self.take(
                alias.unwrap_or(name.to_string()),
                "query",
                !has_default,
                schema,
            ),
            Some("Cookie") => self.take(
                alias.unwrap_or(name.to_string()),
                "cookie",
                !has_default,
                schema,
            ),
            Some("Header") => {
                let mark = mark.as_ref().expect("a place comes from a mark");
                let kept = mark.named.get("convert_underscores").map(String::as_str);
                let spelled = match kept {
                    Some("False") => name.to_string(),
                    _ => name.replace('_', "-"),
                };
                self.take(alias.unwrap_or(spelled), "header", !has_default, schema);
            }
            Some("Body") => {
                let mark = mark.as_ref().expect("a place comes from a mark");
                let embedded = mark.named.get("embed").map(String::as_str) == Some("True");
                self.sent.push(Sent {
                    name: alias.unwrap_or(name.to_string()),
                    required: !has_default,
                    alone: !embedded,
                    carried: JSON,
                    schema,
                });
            }
            _ => match self.whole(at, annotation) {
                true => self.sent.push(Sent {
                    name: name.to_string(),
                    required: !has_default,
                    alone: true,
                    carried: JSON,
                    schema,
                }),
                false => self.take(name.to_string(), "query", !has_default, schema),
            },
        }
    }

    fn take(&mut self, name: String, place: &'static str, required: bool, schema: Value) {
        let same = |one: &&mut Taken| one.name == name && one.place == place;
        match self.taken.iter_mut().find(same) {
            Some(already) => already.required |= required,
            None => self.taken.push(Taken {
                name,
                place,
                required,
                schema,
            }),
        }
    }

    fn modelled(&self, at: usize, what: &Stated) -> bool {
        let project = self.project;
        what.kinds.iter().any(|kind| {
            let found = project.defined(at, headed(kind).0, "class_definition");
            found.is_some_and(|(there, class)| project.is_model(there, class, 0))
        })
    }

    fn whole(&mut self, at: usize, annotation: &str) -> bool {
        let project = self.project;
        let what = stated(annotation);
        let mut whole = false;
        for kind in &what.kinds {
            let head = headed(kind).0;
            let name = last_segment(head);
            let lower = name.starts_with(|c: char| c.is_lowercase());
            if MANY.contains(&name) || KEYED.contains(&name) {
                whole = true;
            } else if let Some((there, class)) = project.defined(at, head, "class_definition") {
                whole |= project.is_model(there, class, 0);
            } else if !lower && !SINGLE.contains(&name) {
                let said = format!(
                    "these files do not define `{name}`, so the request body it describes has \
                     no fields here"
                );
                self.note(at, said);
                whole = true;
            }
        }
        whole
    }

    fn dependency(&mut self, at: usize, target: &str) {
        let project = self.project;
        let function = project.defined(at, target, "function_definition");
        let class = project.defined(at, target, "class_definition");
        match (function, class) {
            (Some((there, function)), _) => {
                if self.seen.insert((there, function.start_byte())) {
                    self.signature(there, function, false);
                }
            }
            (None, Some((there, class))) => {
                if !self.seen.insert((there, class.start_byte())) {
                    return;
                }
                let Some(body) = class.child_by_field_name("body") else {
                    return;
                };
                let mut cursor = body.walk();
                let members: Vec<Node<'_>> = body.named_children(&mut cursor).collect();
                let starts = members.into_iter().map(unwrapped).find(|member| {
                    member.kind() == "function_definition"
                        && project.field(there, *member, "name") == "__init__"
                });
                match starts {
                    Some(starts) => self.signature(there, starts, true),
                    None => {
                        let said = format!(
                            "the dependency `{target}` has no `__init__`, so this view adds \
                             nothing for it"
                        );
                        self.note(there, said);
                    }
                }
            }
            (None, None) => {
                let said = format!(
                    "these files do not define the dependency `{target}`, so what it reads \
                     from the request is missing"
                );
                self.note(at, said);
            }
        }
    }

    fn schema(&mut self, at: usize, annotation: &str) -> Value {
        let what = stated(annotation);
        let inner = match what.kinds.as_slice() {
            [] if what.nullable => return json!({ "type": "null" }),
            [only] => self.plain(at, only),
            _ => json!({}),
        };
        let known = inner.as_object().is_some_and(|fields| !fields.is_empty());
        match what.nullable && known {
            true => json!({ "anyOf": [inner, { "type": "null" }] }),
            false => inner,
        }
    }

    fn plain(&mut self, at: usize, kind: &str) -> Value {
        let project = self.project;
        let (head, inner) = headed(kind);
        let name = last_segment(head);
        match name {
            "int" => json!({ "type": "integer" }),
            "float" => json!({ "type": "number" }),
            "bool" => json!({ "type": "boolean" }),
            "str" => json!({ "type": "string" }),
            "bytes" | "UploadFile" => json!({ "type": "string", "contentMediaType": BYTES }),
            _ if MANY.contains(&name) => match inner.as_slice() {
                [only] => json!({ "type": "array", "items": self.schema(at, only) }),
                _ => json!({ "type": "array" }),
            },
            _ if KEYED.contains(&name) => match inner.as_slice() {
                [_, value] => {
                    json!({ "type": "object", "additionalProperties": self.schema(at, value) })
                }
                _ => json!({ "type": "object" }),
            },
            _ => match project.defined(at, head, "class_definition") {
                Some((there, class)) if project.is_model(there, class, 0) => {
                    let name = project.field(there, class, "name").to_string();
                    if !self.schemas.contains_key(&name) {
                        self.schemas.insert(name.clone(), json!({}));
                        let mut properties = Map::new();
                        let mut required = Vec::new();
                        self.fields(there, class, &mut properties, &mut required, 0);
                        let mut schema = json!({
                            "type": "object",
                            "properties": Value::Object(properties)
                        });
                        if !required.is_empty() {
                            schema["required"] = json!(required);
                        }
                        self.schemas.insert(name.clone(), schema);
                    }
                    json!({ "$ref": format!("#/components/schemas/{name}") })
                }
                _ => json!({}),
            },
        }
    }

    fn fields(
        &mut self,
        at: usize,
        class: Node<'_>,
        properties: &mut Map<String, Value>,
        required: &mut Vec<String>,
        depth: usize,
    ) {
        let project = self.project;
        if depth >= DEPTH {
            return;
        }
        for base in project.bases(at, class) {
            if let Some((there, outer)) = project.defined(at, &base, "class_definition") {
                self.fields(there, outer, properties, required, depth + 1);
            }
        }
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        let mut cursor = body.walk();
        let members: Vec<Node<'_>> = body.named_children(&mut cursor).collect();
        for member in members.into_iter().map(unwrapped) {
            let annotation = project.field(at, member, "type");
            let name = project.field(at, member, "left");
            let hidden = name.starts_with('_') || annotation.starts_with("ClassVar");
            if member.kind() != "assignment" || annotation.is_empty() || hidden {
                continue;
            }
            let value = member.child_by_field_name("right");
            let value = value.map(|value| project.text(at, value));
            let field = value.filter(|value| last_segment(headed_call(value)) == "Field");
            let field = field.and_then(Mark::read);
            let defaults = match &field {
                Some(field) => field.defaults(),
                None => value.is_some(),
            };
            let shown = field.as_ref().and_then(|field| field.text("alias"));
            let shown = shown.unwrap_or(name.to_string());
            required.retain(|one| *one != shown);
            if !defaults {
                required.push(shown.clone());
            }
            let schema = self.schema(at, annotation);
            properties.insert(shown, schema);
        }
    }

    fn body(&self) -> Option<Value> {
        let schema = match self.sent.as_slice() {
            [] => return None,
            [only] if only.alone => only.schema.clone(),
            many => {
                let mut properties = Map::new();
                for one in many {
                    properties.insert(one.name.clone(), one.schema.clone());
                }
                let needed = many.iter().filter(|one| one.required);
                let needed: Vec<&str> = needed.map(|one| one.name.as_str()).collect();
                let mut schema = json!({
                    "type": "object",
                    "properties": Value::Object(properties)
                });
                if !needed.is_empty() {
                    schema["required"] = json!(needed);
                }
                schema
            }
        };
        let carried = [PARTS, FORM].into_iter().find(|kind| {
            let mut sent = self.sent.iter();
            sent.any(|one| one.carried == *kind)
        });
        let carried = carried.unwrap_or(JSON);
        let mut body = json!({ "content": { carried: { "schema": schema } } });
        if self.sent.iter().any(|one| one.required) {
            body["required"] = json!(true);
        }
        Some(body)
    }
}

fn uploaded(kind: &str) -> bool {
    let (head, inner) = headed(kind);
    last_segment(head) == "UploadFile" || inner.into_iter().any(uploaded)
}

fn headed_call(written: &str) -> &str {
    written.split('(').next().unwrap_or(written)
}

struct Offer {
    verbs: Vec<String>,
    path: String,
    receiver: String,
    needs: Vec<(usize, String)>,
}

fn offer(
    project: &Project,
    at: usize,
    call: Node<'_>,
    root: &Path,
    notes: &mut Vec<String>,
) -> Option<Offer> {
    let function = call.child_by_field_name("function")?;
    let verb = project.field(at, function, "attribute");
    let verbs: Vec<String> = match verb {
        "api_route" | "add_api_route" => match project.argument(at, call, "methods") {
            Some(list) => {
                let mut cursor = list.walk();
                let all: Vec<Node<'_>> = list.named_children(&mut cursor).collect();
                let read = all.into_iter().map(|one| project.value(at, one, 0));
                let read: Option<Vec<String>> = read.collect();
                read?.iter().map(|verb| verb.to_lowercase()).collect()
            }
            None => vec!["get".to_string()],
        },
        verb if METHODS.contains(&verb) => vec![verb.to_string()],
        _ => return None,
    };
    let written = project
        .placed(call, 0)
        .or_else(|| project.argument(at, call, "path"))?;
    let Some(path) = project.value(at, written, 0) else {
        notes.push(format!(
            "{}: the program computes the path `{}`, so this view leaves its route out",
            relative(root, &project.files[at].path),
            project.text(at, written)
        ));
        return None;
    };
    Some(Offer {
        verbs,
        path,
        receiver: project.field(at, function, "object").to_string(),
        needs: project.needs(at, call),
    })
}

struct Contract<'a> {
    project: &'a Project,
    mounting: Mounting,
    root: &'a Path,
    paths: Map<String, Value>,
    schemas: Map<String, Value>,
    notes: Vec<String>,
}

impl Contract<'_> {
    fn serve(&mut self, at: usize, offer: &Offer, there: usize, function: Node<'_>) {
        let reaches = self.mounting.reaches(self.project, at, &offer.receiver, 0);
        for (prefix, needs) in reaches {
            let route = format!("{prefix}{}", offer.path);
            let mut reading = Reading {
                project: self.project,
                root: self.root,
                in_path: nextjs::path_parameters(&route),
                taken: Vec::new(),
                sent: Vec::new(),
                seen: BTreeSet::new(),
                notes: &mut self.notes,
                schemas: &mut self.schemas,
            };
            reading.signature(there, function, false);
            for (from, target) in needs.iter().chain(&offer.needs) {
                reading.dependency(*from, target);
            }
            let body = reading.body();
            let places = ["path", "query", "header", "cookie"];
            let parameters: Vec<Value> = places
                .iter()
                .flat_map(|place| reading.taken.iter().filter(move |one| one.place == *place))
                .map(|one| {
                    json!({
                        "name": one.name,
                        "in": one.place,
                        "required": one.required,
                        "schema": one.schema
                    })
                })
                .collect();
            let entry = self
                .paths
                .entry(route.clone())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("a path item is an object");
            for verb in &offer.verbs {
                let mut operation = json!({
                    "operationId": format!("{verb}{}", operation_suffix(&route)),
                    "parameters": parameters,
                    "responses": {
                        "default": { "description": "not declared by the source" }
                    }
                });
                if let Some(body) = &body {
                    operation["requestBody"] = body.clone();
                }
                entry.insert(verb.clone(), operation);
            }
        }
    }

    fn added(&mut self, at: usize, node: Node<'_>) -> bool {
        let project = self.project;
        let handler = project
            .placed(node, 1)
            .or_else(|| project.argument(at, node, "endpoint"));
        let Some(handler) = handler else {
            return false;
        };
        let written = project.text(at, handler);
        let (from, name) = match project.held(written) {
            Some((there, held)) => (there, project.text(there, held)),
            None => (at, written),
        };
        let defined = project.defined(from, name, "function_definition");
        let read = offer(project, at, node, self.root, &mut self.notes);
        match (read, defined) {
            (Some(offer), Some((there, function))) => {
                self.serve(at, &offer, there, function);
                true
            }
            (Some(_), None) => {
                let file = relative(self.root, &project.files[at].path);
                let note = format!(
                    "{file}: these files do not define the handler `{name}`, so this view \
                     leaves its route out"
                );
                if !self.notes.contains(&note) {
                    self.notes.push(note);
                }
                false
            }
            (None, _) => false,
        }
    }

    fn file(&mut self, at: usize) -> bool {
        let project = self.project;
        let mut found_here = false;
        let mut stack = vec![project.files[at].parsed.root()];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
            match node.kind() {
                "decorated_definition" => {
                    let function = node.child_by_field_name("definition");
                    let Some(function) = function.filter(|f| f.kind() == "function_definition")
                    else {
                        continue;
                    };
                    let mut inside = node.walk();
                    let calls: Vec<Node<'_>> = node
                        .children(&mut inside)
                        .filter(|child| child.kind() == "decorator")
                        .filter_map(|decorator| decorator.named_child(0))
                        .filter(|call| call.kind() == "call")
                        .collect();
                    for call in calls {
                        let read = offer(project, at, call, self.root, &mut self.notes);
                        if let Some(offer) = read {
                            found_here = true;
                            self.serve(at, &offer, at, function);
                        }
                    }
                }
                "call" => {
                    let function = node.child_by_field_name("function");
                    let added = function.map(|f| project.field(at, f, "attribute"));
                    if added != Some("add_api_route") {
                        continue;
                    }
                    let rounds = project.rounds(at, node);
                    for round in rounds.unwrap_or_else(|| vec![Vec::new()]) {
                        project.held.replace(round);
                        found_here |= self.added(at, node);
                    }
                    project.held.replace(Vec::new());
                }
                _ => {}
            }
        }
        found_here
    }
}

pub fn from_fastapi(title: &str, root: &Path, files: &[PathBuf]) -> Result<Baseline> {
    let parsers = Parsers::new();
    let mut notes = Vec::new();
    let project = Project::read(&parsers, files, root, &mut notes);
    let mounting = Mounting::read(&project, root, &mut notes);
    let mut contract = Contract {
        project: &project,
        mounting,
        root,
        paths: Map::new(),
        schemas: Map::new(),
        notes,
    };
    let mut routes = Vec::new();
    for (at, file) in project.files.iter().enumerate() {
        if contract.file(at) {
            routes.push(file.path.clone());
        }
    }

    let document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": title,
            "version": "0.0.0",
            "description": include_str!("fastapi.txt").trim(),
        },
        "paths": Value::Object(contract.paths),
        "components": { "schemas": Value::Object(contract.schemas) },
    });

    Ok(Baseline {
        document,
        notes: contract.notes,
        routes,
    })
}
