//! An OpenAPI document derived from a Next.js route tree.

use crate::transpile::ir::Type;
use crate::transpile::nextjs::{self, Model};
use anyhow::Result;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// An OpenAPI document, and what could not be put in it.
pub struct Baseline {
    pub document: Value,
    /// One line per thing a reader must not take the document to have settled.
    pub notes: Vec<String>,
    /// The route files behind it.
    pub routes: Vec<PathBuf>,
}

/// Build a baseline from every Next.js API route under `files`.
pub fn from_routes(title: &str, root: &Path, files: &[PathBuf]) -> Result<Baseline> {
    let mut paths: Map<String, Value> = Map::new();
    let mut schemas: Map<String, Value> = Map::new();
    let mut notes = Vec::new();
    let mut routes = Vec::new();

    // Every shape the tree declares, wherever it sits.
    let mut declared: std::collections::BTreeMap<String, Model> = std::collections::BTreeMap::new();
    for file in files {
        for model in nextjs::models_in(file).unwrap_or_default() {
            declared.entry(model.name.clone()).or_insert(model);
        }
    }

    for file in files
        .iter()
        .filter(|f| nextjs::is_api_route(f) || nextjs::is_server_module(f))
    {
        let plan = match nextjs::plan(file) {
            Ok(plan) => plan,
            Err(e) => {
                // A route this cannot read is a hole in the baseline, and the diff it
                // is for would silently pass over it.
                notes.push(format!("{} could not be read: {e}", relative(root, file)));
                continue;
            }
        };
        routes.push(file.clone());

        for model in &plan.models {
            schemas.insert(model.name.clone(), schema_of(model, &mut notes));
        }
        for (_, name) in &plan.bodies {
            if let Some(model) = declared.get(name) {
                schemas.insert(model.name.clone(), schema_of(model, &mut notes));
            }
        }

        // A server function takes its arguments in the framework's own wire encoding, not a
        // JSON body this document could describe.
        if nextjs::is_server_module(file) {
            notes.push(format!(
                "{}: server functions take their arguments in the framework's own \
                 encoding. Their payloads are not in this document",
                relative(root, file)
            ));
        }

        // One entry per endpoint.
        for (method, route) in &plan.endpoints {
            let entry = paths
                .entry(route.clone())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("a path item is an object");

            let parameters: Vec<Value> = nextjs::path_parameters(route)
                .into_iter()
                .map(|name| {
                    json!({
                        "name": name,
                        "in": "path",
                        "required": true,
                        // Every Next.js path segment arrives as text; a narrower type
                        // would be a guess about what the handler does with it.
                        "schema": { "type": "string" }
                    })
                })
                .collect();

            // The path parameters, plus whatever this handler reads out of the query.
            let mut all = parameters.clone();
            for (_, name) in plan.queries.iter().filter(|(m, _)| m == method) {
                all.push(json!({
                    "name": name,
                    "in": "query",
                    // Nothing says it is required: a handler that defaults it and a
                    // handler that rejects the request without it read the same way.
                    "required": false,
                    "schema": { "type": "string" }
                }));
            }
            let mut operation = json!({
                "operationId": format!("{}{}", method.to_lowercase(), operation_suffix(route)),
                "parameters": all,
                "responses": {
                    "default": { "description": "not declared by the source" }
                }
            });
            // The body the handler validates, linked to the operation that validates it.
            if let Some((_, schema)) = plan.bodies.iter().find(|(m, _)| m == method) {
                match declared.contains_key(schema) || plan.models.iter().any(|m| m.name == *schema)
                {
                    true => {
                        operation["requestBody"] = json!({
                            "required": true,
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": format!("#/components/schemas/{schema}") }
                                }
                            }
                        });
                    }
                    false => notes.push(format!(
                        "{}: {method} validates its body with `{schema}`, which nothing this \
                         document can see declares. The contract omits the body",
                        relative(root, file)
                    )),
                }
            }
            entry.insert(method.to_lowercase(), operation);
        }

        if !plan.models.is_empty() {
            notes.push(format!(
                "{}: declares {}. Nothing says which operation consumes it, so it sits \
                 in `components` and nothing references it",
                relative(root, file),
                plan.models
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }

        // A handler this could not read whole may be reaching into the URL in the part it could
        // not read.
        if plan.fidelity.carried_verbatim > 0 {
            notes.push(format!(
                "{}: {} statement(s) would not read; this document omits any query \
                 parameter one of them reads",
                relative(root, file),
                plan.fidelity.carried_verbatim
            ));
        }

        // In the source's own words.
        if !plan.statuses.is_empty() {
            notes.push(format!(
                "{}: returns status {}. Next.js settles a status inside the handler, \
                 by `NextResponse.json(..., {{ status }})` or `new Response(..., \
                 {{ status }})`. The responses here stay `default` and do not carry it.",
                relative(root, file),
                plan.statuses.join(", ")
            ));
        }
    }

    // The other five frameworks that declare a route.
    let mut frameworks: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for file in files {
        if names_fastapi(file) {
            continue;
        }
        let Ok(Some((framework, endpoints))) = crate::transpile::routes::endpoints_in(file) else {
            continue;
        };
        frameworks.insert(framework.to_string());
        for endpoint in endpoints {
            let entry = paths
                .entry(endpoint.url.clone())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("a path item is an object");
            let method = endpoint.method.to_lowercase();
            if entry.contains_key(&method) {
                continue;
            }
            let parameters: Vec<Value> = nextjs::path_parameters(&endpoint.url)
                .into_iter()
                .map(|name| {
                    json!({
                        "name": name,
                        "in": "path",
                        "required": true,
                        // A path segment arrives as text.
                        "schema": { "type": "string" }
                    })
                })
                .collect();
            entry.insert(
                method.clone(),
                json!({
                    "operationId": format!("{method}{}", operation_suffix(&endpoint.url)),
                    "parameters": parameters,
                    "responses": {
                        "default": { "description": "not declared by the source" }
                    }
                }),
            );
        }
        routes.push(file.clone());
        // Each framework declares a handler's body its own way, and none of the five
        // say it beside the route.
        notes.push(format!(
            "{}: read as {framework}. Paths and methods are exact. Each handler \
             declares its body away from the route, so this document omits it",
            relative(root, file),
            framework = framework
        ));
    }

    let read_from = match frameworks.is_empty() {
        true => "a Next.js route tree".to_string(),
        false => format!(
            "a Next.js route tree and the {} routes beside it",
            frameworks.into_iter().collect::<Vec<_>>().join(", ")
        ),
    };
    let document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": title,
            "version": "0.0.0",
            "description": format!(
                "Derived from {read_from} by fun-refactor. Paths, methods and path \
                 parameters are exact. Schemas are as good as what the source declared. \
                 The source declares no responses, so they read `default` here rather \
                 than something invented. See the notes beside it."
            ),
        },
        "paths": Value::Object(paths),
        "components": { "schemas": Value::Object(schemas) },
    });

    Ok(Baseline {
        document,
        notes,
        routes,
    })
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .display()
        .to_string()
}

/// A suffix that makes an operation id unique without inventing a name.
fn operation_suffix(route: &str) -> String {
    let mut out = String::new();
    for part in route.split('/') {
        let cleaned: String = part
            .trim_matches(|c| c == '{' || c == '}')
            .split(':')
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        if cleaned.is_empty() {
            continue;
        }
        let mut chars = cleaned.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

fn schema_of(model: &Model, notes: &mut Vec<String>) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for (name, ty) in &model.fields {
        let Some(ty) = ty else {
            notes.push(format!(
                "{}.{name}: no declared type, so it is `{{}}`, which means anything",
                model.name
            ));
            properties.insert(name.clone(), json!({}));
            continue;
        };
        // Optional says the field may be absent, which OpenAPI spells by leaving it out
        // of `required` and not by changing its type.
        let optional = matches!(ty, Type::Optional(_));
        if !optional {
            required.push(Value::String(name.clone()));
        }
        properties.insert(name.clone(), json_type(ty));
    }
    let mut schema = json!({ "type": "object", "properties": Value::Object(properties) });
    if !required.is_empty() {
        schema["required"] = Value::Array(required);
    }
    schema
}

/// The IR's type, as OpenAPI spells it.
fn json_type(ty: &Type) -> Value {
    match ty {
        Type::String => json!({ "type": "string" }),
        Type::Int => json!({ "type": "integer" }),
        Type::Float => json!({ "type": "number" }),
        Type::Bool => json!({ "type": "boolean" }),
        Type::Unit => json!({ "type": "null" }),
        Type::List(inner) => json!({ "type": "array", "items": json_type(inner) }),
        // JSON Schema has no set.
        Type::Set(inner) => {
            json!({ "type": "array", "items": json_type(inner), "uniqueItems": true })
        }
        Type::Map(_, value) => {
            json!({ "type": "object", "additionalProperties": json_type(value) })
        }
        Type::Optional(inner) => json_type(inner),
        // JSON Schema describes data, and a function is not data.
        Type::Fn { .. } => json!({}),
        Type::Tuple(parts) => json!({
            "type": "array",
            "prefixItems": parts.iter().map(json_type).collect::<Vec<_>>(),
        }),
        Type::Named { name, .. } => match name.as_str() {
            "datetime" => json!({ "type": "string", "format": "date-time" }),
            // A type this tool does not know is not a type OpenAPI can be told about.
            _ => json!({}),
        },
    }
}

fn names_fastapi(file: &Path) -> bool {
    if crate::lang::detect(file) != Some(crate::lang::Language::Python) {
        return false;
    }
    let Ok(source) = crate::vfs::read_to_string(file) else {
        return false;
    };
    source.lines().map(str::trim_start).any(|line| {
        ["from fastapi", "import fastapi"]
            .iter()
            .any(|start| line.starts_with(start))
    })
}

impl Baseline {
    pub fn absorb(&mut self, other: Baseline) {
        let theirs = match other.document.get("paths").and_then(Value::as_object) {
            Some(paths) => paths.clone(),
            None => Map::new(),
        };
        if let Some(paths) = self.document["paths"].as_object_mut() {
            for (path, operations) in theirs {
                let entry = paths.entry(path).or_insert_with(|| json!({}));
                let (Some(entry), Some(operations)) =
                    (entry.as_object_mut(), operations.as_object())
                else {
                    continue;
                };
                for (method, operation) in operations {
                    entry
                        .entry(method.clone())
                        .or_insert_with(|| operation.clone());
                }
            }
        }
        for note in other.notes {
            if !self.notes.contains(&note) {
                self.notes.push(note);
            }
        }
        for route in other.routes {
            if !self.routes.contains(&route) {
                self.routes.push(route);
            }
        }
    }
}

/// The contract a FastAPI tree *declares*, read the same way FastAPI reads it.
pub fn from_fastapi(title: &str, root: &Path, files: &[PathBuf]) -> Result<Baseline> {
    const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

    let parsers = crate::parse::Parsers::new();
    let mut paths: Map<String, Value> = Map::new();
    let mut notes = Vec::new();
    let mut routes = Vec::new();
    let mounting = Mounting::read(&parsers, files, &mut notes, root);

    for file in files {
        if crate::lang::detect(file) != Some(crate::lang::Language::Python) {
            continue;
        }
        let source = crate::vfs::read_to_string(file)?;
        let parsed = parsers.parse(crate::lang::Language::Python, &source)?;
        if parsed.has_errors() {
            notes.push(format!(
                "{}: does not parse cleanly, so what it declares is a guess",
                relative(root, file)
            ));
            continue;
        }

        let mut found_here = false;
        let mut stack = vec![parsed.root()];
        let mut cursor = parsed.root().walk();
        while let Some(node) = stack.pop() {
            for child in node.children(&mut cursor) {
                stack.push(child);
            }
            if node.kind() != "decorated_definition" {
                continue;
            }
            let mut children = node.walk();
            let parts: Vec<_> = node.children(&mut children).collect();
            let Some(function) = parts.iter().find(|c| c.kind() == "function_definition") else {
                continue;
            };
            for decorator in parts.iter().filter(|c| c.kind() == "decorator") {
                let text = decorator.utf8_text(source.as_bytes()).unwrap_or("");
                let Some((verb, written)) = route_of(text, METHODS) else {
                    continue;
                };
                found_here = true;
                let receiver = text.trim_start_matches('@').trim();
                let receiver = receiver.rsplit_once('.').map_or("", |(before, _)| before);
                for prefix in mounting.prefixes(file, receiver, 0) {
                    let route = format!("{prefix}{written}");
                    let parameters = signature_of(*function, &source, &route);
                    let entry = paths
                        .entry(route.clone())
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                        .expect("a path item is an object");
                    entry.insert(
                        verb.clone(),
                        json!({
                            "operationId": format!("{verb}{}", operation_suffix(&route)),
                            "parameters": parameters,
                            "responses": {
                                "default": { "description": "not declared by the source" }
                            }
                        }),
                    );
                }
            }
        }
        if found_here {
            routes.push(file.clone());
        }
    }

    let document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": title,
            "version": "0.0.0",
            "description":
                "Derived from a FastAPI router by fun-refactor, by reading the decorators \
                 and the signatures. The paths carry each prefix written as text. What a router \
                 does at run time is not here: a computed prefix, a dependency, or a \
                 route added at run time.",
        },
        "paths": Value::Object(paths),
        "components": { "schemas": {} },
    });

    Ok(Baseline {
        document,
        notes,
        routes,
    })
}

#[derive(Default)]
struct Mounting {
    own: std::collections::BTreeMap<(PathBuf, String), String>,
    imports: std::collections::BTreeMap<(PathBuf, String), (String, String)>,
    mounts: Vec<Mount>,
}

struct Mount {
    file: PathBuf,
    parent: String,
    child: String,
    prefix: String,
}

impl Mounting {
    fn read(
        parsers: &crate::parse::Parsers,
        files: &[PathBuf],
        notes: &mut Vec<String>,
        root: &Path,
    ) -> Self {
        let mut found = Mounting::default();
        for file in files {
            if crate::lang::detect(file) != Some(crate::lang::Language::Python) {
                continue;
            }
            let Ok(source) = crate::vfs::read_to_string(file) else {
                continue;
            };
            let Ok(parsed) = parsers.parse(crate::lang::Language::Python, &source) else {
                continue;
            };
            let text = |node: tree_sitter::Node<'_>| {
                node.utf8_text(source.as_bytes()).unwrap_or("").to_string()
            };
            let field = |node: tree_sitter::Node<'_>, name: &str| {
                node.child_by_field_name(name).map(text).unwrap_or_default()
            };
            let mut prefix_of = |call: tree_sitter::Node<'_>| {
                let Some(arguments) = call.child_by_field_name("arguments") else {
                    return String::new();
                };
                let mut cursor = arguments.walk();
                let written = arguments
                    .named_children(&mut cursor)
                    .filter(|a| a.kind() == "keyword_argument" && field(*a, "name") == "prefix")
                    .map(|a| field(a, "value"))
                    .next();
                match written {
                    None => String::new(),
                    Some(value) => match unquoted(&value) {
                        Some(prefix) => prefix,
                        None => {
                            notes.push(format!(
                                "{}: the program computes the prefix `{value}`, so its routes appear \
                                 without it",
                                relative(root, file)
                            ));
                            String::new()
                        }
                    },
                }
            };
            let mut stack = vec![parsed.root()];
            while let Some(node) = stack.pop() {
                let mut cursor = node.walk();
                stack.extend(node.children(&mut cursor));
                match node.kind() {
                    "assignment" => {
                        let Some(right) = node.child_by_field_name("right") else {
                            continue;
                        };
                        let made = field(right, "function");
                        if right.kind() == "call" && made.rsplit('.').next() == Some("APIRouter") {
                            let key = (file.clone(), field(node, "left"));
                            found.own.insert(key, prefix_of(right));
                        }
                    }
                    "call" => {
                        let Some(function) = node.child_by_field_name("function") else {
                            continue;
                        };
                        if field(function, "attribute") != "include_router" {
                            continue;
                        }
                        let child = node
                            .child_by_field_name("arguments")
                            .and_then(|arguments| arguments.named_child(0))
                            .map(text)
                            .unwrap_or_default();
                        found.mounts.push(Mount {
                            file: file.clone(),
                            parent: field(function, "object"),
                            child,
                            prefix: prefix_of(node),
                        });
                    }
                    "import_from_statement" | "import_statement" => {
                        let module = field(node, "module_name");
                        let module = module.trim_start_matches('.');
                        let stem = module.rsplit('.').next().unwrap_or("").to_string();
                        let mut cursor = node.walk();
                        for name in node.children_by_field_name("name", &mut cursor) {
                            let (original, local) = match name.kind() {
                                "aliased_import" => (field(name, "name"), field(name, "alias")),
                                _ => (text(name), text(name)),
                            };
                            let last = original.rsplit('.').next().unwrap_or("").to_string();
                            let origin = match node.kind() {
                                "import_statement" => (last, String::new()),
                                _ => (stem.clone(), last),
                            };
                            found.imports.insert((file.clone(), local), origin);
                        }
                    }
                    _ => {}
                }
            }
        }
        found
    }

    fn names(&self, mount: &Mount, file: &Path, router: &str) -> bool {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let imported = |local: &str| self.imports.get(&(mount.file.clone(), local.to_string()));
        match mount.child.rsplit_once('.') {
            Some((module, name)) => {
                let direct = module.rsplit('.').next() == Some(stem);
                let through = imported(module).is_some_and(|(from, name)| match name.is_empty() {
                    true => from == stem,
                    false => name == stem,
                });
                name == router && (direct || through)
            }
            None => match imported(&mount.child) {
                Some((from, name)) => from == stem && name == router,
                None => mount.file == file && mount.child == router,
            },
        }
    }

    fn prefixes(&self, file: &Path, router: &str, depth: usize) -> Vec<String> {
        let Some(own) = self.own.get(&(file.to_path_buf(), router.to_string())) else {
            return vec![String::new()];
        };
        let mut found = Vec::new();
        if depth < 8 {
            for mount in self.mounts.iter().filter(|m| self.names(m, file, router)) {
                for outer in self.prefixes(&mount.file, &mount.parent, depth + 1) {
                    found.push(format!("{outer}{}{own}", mount.prefix));
                }
            }
        }
        match found.is_empty() {
            true => vec![own.clone()],
            false => found,
        }
    }
}

fn unquoted(written: &str) -> Option<String> {
    let quote = written.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let inner = written.strip_prefix(quote)?.strip_suffix(quote)?;
    (!inner.contains(quote) && !inner.contains('\\')).then(|| inner.to_string())
}

/// `@router.get("/pets/{pet_id}")`, the method and the path it answers.
fn route_of(decorator: &str, methods: &[&str]) -> Option<(String, String)> {
    let after_dot = decorator.rsplit_once('.')?.1;
    let (verb, rest) = after_dot.split_once('(')?;
    let verb = verb.trim();
    if !methods.contains(&verb) {
        return None;
    }
    // The first string literal in the call is the path; anything after it is a keyword
    // argument, and `status_code=201` is not a URL.
    let opened = rest.find(['"', '\''])?;
    let quote = rest.as_bytes()[opened] as char;
    let rest = &rest[opened + 1..];
    let closed = rest.find(quote)?;
    Some((verb.to_string(), rest[..closed].to_string()))
}

/// The parameters a handler declares, sorted into path and query.
fn signature_of(function: tree_sitter::Node<'_>, source: &str, route: &str) -> Vec<Value> {
    let in_path = nextjs::path_parameters(route);
    let Some(list) = function.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    let mut out = Vec::new();
    for parameter in list.named_children(&mut cursor) {
        let text = parameter.utf8_text(source.as_bytes()).unwrap_or("");
        let (name, annotation) = match text.split_once(':') {
            Some((name, annotation)) => (name.trim(), annotation.trim()),
            None => (text.trim(), ""),
        };
        let name = name.split('=').next().unwrap_or(name).trim();
        if name.is_empty() || name == "self" {
            continue;
        }
        if matches!(annotation, "Request" | "Response") {
            continue;
        }
        let where_it_comes_from = match in_path.iter().any(|p| p == name) {
            true => "path",
            // A parameter annotated with a model is the request body.
            false if annotation.starts_with(|c: char| c.is_uppercase()) => continue,
            false => "query",
        };
        // The source annotated the parameter, and FastAPI coerces the path segment to what it
        // says.
        let schema = match annotation.split('=').next().unwrap_or("").trim() {
            "int" => json!({ "type": "integer" }),
            "float" => json!({ "type": "number" }),
            "bool" => json!({ "type": "boolean" }),
            _ => json!({ "type": "string" }),
        };
        out.push(json!({
            "name": name,
            "in": where_it_comes_from,
            "required": where_it_comes_from == "path" || !parameter.kind().contains("default"),
            "schema": schema
        }));
    }
    out
}
