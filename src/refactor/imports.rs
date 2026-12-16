//! Organize imports: drop the ones nothing names, sort the rest.

use super::evaluation::Evaluation;
use super::{Refusal, Warning, WarningKind};
use crate::edit::{full_line_span, Edit, EditSet};
use crate::index::Index;
use crate::lang::Language;
use crate::model::{Import, SymbolKind};
use crate::parse::{Parsed, Parsers};
use crate::span::{LineIndex, Span};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

/// An import reorganisation that has been worked out but not applied.
#[derive(Debug)]
pub struct ImportsPlan {
    pub file: PathBuf,
    pub language: Language,
    pub edits: EditSet,
    pub warnings: Vec<Warning>,
    /// Statements dropped because nothing in the file names what they bind.
    pub removed: Vec<RemovedImport>,
    /// Number of contiguous blocks whose statements changed order.
    pub sorted_blocks: usize,
    /// What each touched statement's lines become, with no reordering in it.
    pub replacements: Vec<(Span, String)>,
}

/// Uses a language makes of an imported name without ever spelling it where a query can see it.
#[derive(Debug, Default)]
struct InvisibleUses {
    /// Python names re-exported through `__all__`.
    reexported: HashSet<String>,
    /// True when the file is a package's `__init__.py`.
    package_init: bool,
    /// TypeScript names appearing inside a `{...}` type in a JSDoc comment.
    jsdoc_types: HashSet<String>,
    /// TypeScript names given to a `@jsx` / `@jsxFrag` / `@jsxImportSource` pragma.
    jsx_pragma: HashSet<String>,
    /// TypeScript names used under a `typeof` type query.
    type_queries: HashSet<String>,
    /// Spans of TypeScript import statements carrying a `type` modifier.
    type_only: HashSet<Span>,
    /// Python imports whose absence the code around them handles or needs.
    required: HashSet<Span>,
}

impl InvisibleUses {
    fn collect(language: Language, parsed: &Parsed, source: &str, file: &Path) -> Self {
        let mut uses = InvisibleUses {
            package_init: language == Language::Python
                && file.file_name().is_some_and(|name| name == "__init__.py"),
            ..Default::default()
        };
        match language {
            Language::Python => for_each_node(parsed.root(), |node| {
                if node.kind().starts_with("import") && needed_where_it_stands(node) {
                    uses.required.insert(Span::from(node));
                }
                if !matches!(node.kind(), "assignment" | "augmented_assignment") {
                    return;
                }
                let names_all = node
                    .child_by_field_name("left")
                    .is_some_and(|left| text_of(left, source) == "__all__");
                if names_all {
                    for_each_node(node, |inner| {
                        if inner.kind() == "string_content" {
                            uses.reexported.insert(text_of(inner, source).to_string());
                        }
                    });
                }
            }),
            Language::TypeScript | Language::Tsx => {
                for_each_node(parsed.root(), |node| match node.kind() {
                    "comment" => {
                        let text = text_of(node, source);
                        uses.jsdoc_types.extend(braced_identifiers(text));
                        uses.jsx_pragma.extend(jsx_pragma_names(text));
                    }
                    "type_query" => {
                        for_each_node(node, |inner| {
                            if matches!(inner.kind(), "identifier" | "type_identifier") {
                                uses.type_queries.insert(text_of(inner, source).to_string());
                            }
                        });
                    }
                    "import_statement" => {
                        // The `type` modifier of `import type {...}` and of an inline `{ type X
                        // }` is an anonymous token.
                        let mut type_only = false;
                        for_each_node(node, |inner| {
                            if inner.kind() == "type" && !inner.is_named() {
                                type_only = true;
                            }
                        });
                        if type_only {
                            uses.type_only.insert(Span::from(node));
                        }
                    }
                    _ => {}
                });
            }
            _ => {}
        }
        uses
    }
}

/// Why an import nothing names stays, or `None` where it may go.
fn hold_back_reason(
    index: &Index,
    file: &Path,
    language: Language,
    statement: &Statement,
    uses: &InvisibleUses,
) -> Option<String> {
    // An attribute above the statement makes its liveness a property of the configuration.
    if statement.guarded {
        return Some(format!(
            "'{}' is guarded by an attribute, so whether a build uses it depends \
             on the configuration, which this index cannot see. It stays",
            statement.path
        ));
    }
    if statement.re_export {
        return Some(format!(
            "'{}' re-exports a name. Consumers outside this workspace can name it, so it stays.",
            statement.path
        ));
    }
    match language {
        // Any upper-camel-case name may be a trait, and there is no way to tell from syntax
        // alone for a name another crate declares.
        Language::Rust => {
            if let Some(binding) = statement
                .bindings
                .iter()
                .find(|binding| rust_child_uses_binding(index, file, binding))
            {
                return Some(format!(
                    "'{}' binds '{binding}' for a child module through `super`, so it stays.",
                    statement.path
                ));
            }
            let binding = statement
                .bindings
                .iter()
                .filter(|binding| binding.chars().next().is_some_and(char::is_uppercase))
                .find(|binding| {
                    !rust_binding_is_known_concrete_type(index, file, statement, binding)
                })?;
            Some(format!(
                "'{}' binds '{binding}', which nothing names. Code reaches a trait \
                 through its methods, never by name, so this stays. Remove it by \
                 hand if it really has no use",
                statement.path
            ))
        }

        Language::Python => {
            // `from __future__ import annotations` changes how the whole file is compiled.
            if statement.path == "__future__" {
                return Some(format!(
                    "'{}' is a __future__ import: it changes how the compiler reads the file \
                     instead of binding a name anyone spells, so it always stays",
                    statement.path
                ));
            }
            if let Some(binding) = statement
                .bindings
                .iter()
                .find(|binding| uses.reexported.contains(*binding))
            {
                return Some(format!(
                    "'{}' binds '{binding}', which nothing names but __all__ re-exports, \
                     so importing it is what publishes it",
                    statement.path
                ));
            }
            if uses.required.contains(&statement.span) {
                return Some(format!(
                    "'{}' stands alone in its block or inside a `try`, so the code around it \
                     depends on the import happening",
                    statement.path
                ));
            }
            if let Some(reader) = statement
                .bindings
                .iter()
                .find_map(|binding| python_reader(index, file, binding))
            {
                return Some(format!(
                    "{} reads a name that '{}' binds here, so it stays",
                    reader.display(),
                    statement.path
                ));
            }
            if uses.package_init {
                return Some(format!(
                    "'{}' is imported in a package __init__.py, which re-exports \
                     what it binds as package API, so it stays",
                    statement.path
                ));
            }
            // `import myapp.handlers` binds only `myapp`; the point of writing the
            // submodule out is to run its registration side effects at import time.
            if !statement.explicit_binding && statement.path.contains('.') {
                return Some(format!(
                    "'{}' imports a submodule: nothing names the '{}' it binds, but the \
                     statement may exist to run the submodule's registration side \
                     effects, so it stays",
                    statement.path,
                    statement.bindings.join(", ")
                ));
            }
            None
        }

        Language::TypeScript | Language::Tsx => {
            if uses.type_only.contains(&statement.span) {
                return Some(format!(
                    "'{}' is a type-only import; its uses are all in type positions, \
                     which the fact queries do not capture in full, so it stays",
                    statement.path
                ));
            }
            if let Some(binding) = statement
                .bindings
                .iter()
                .find(|binding| uses.type_queries.contains(*binding))
            {
                return Some(format!(
                    "'{}' binds '{binding}', which a `typeof {binding}` type query names. \
                     No reference records a type position, so it stays",
                    statement.path
                ));
            }
            if let Some(binding) = statement
                .bindings
                .iter()
                .find(|binding| uses.jsdoc_types.contains(*binding))
            {
                return Some(format!(
                    "'{}' binds '{binding}', which a JSDoc type comment names; no reference \
                     records that use, so it stays",
                    statement.path
                ));
            }
            if let Some(binding) = statement
                .bindings
                .iter()
                .find(|binding| uses.jsx_pragma.contains(*binding))
            {
                return Some(format!(
                    "'{}' binds '{binding}', which a JSX pragma comment names as the \
                     factory every JSX element compiles to, so it stays",
                    statement.path
                ));
            }
            None
        }

        // A Go import binds the imported package's *package clause*, which is a fact about the
        // other package's source.
        Language::Go if !statement.explicit_binding && !statement.binding_certain => Some(format!(
            "'{}' is a Go import whose local name is its package clause, and that \
                 package is not in the scan; '{}' is only a guess from the path, so the \
                 import stays",
            statement.path,
            if statement.bindings.is_empty() {
                "<no name could be guessed>".to_string()
            } else {
                statement.bindings.join(", ")
            }
        )),

        // Zig needs no guard: `@import` yields an ordinary container-level `const`, and every
        // use of it spells that const's name.
        _ => None,
    }
}

fn needed_where_it_stands(import: Node<'_>) -> bool {
    let alone = import
        .parent()
        .is_some_and(|block| block.kind() == "block" && super::blocks::named(block).len() == 1);
    let mut current = import.parent();
    while let Some(node) = current {
        if node.kind() == "try_statement" {
            return true;
        }
        current = node.parent();
    }
    alone
}

/// Another Python file that takes `binding` from this one.
fn python_reader(index: &Index, file: &Path, binding: &str) -> Option<PathBuf> {
    index
        .files()
        .filter(|(other, info)| info.language == Language::Python && *other != file)
        .find(|(other, info)| {
            let reaches =
                |path: &str| index.resolve_import_path(other, path).as_deref() == Some(file);
            let mut imports = false;
            for import in &info.imports {
                if reaches(&import.path) {
                    imports = true;
                    if import.names.iter().any(|name| name.original == binding) {
                        return true;
                    }
                }
                imports |= import.names.iter().any(|name| {
                    submodule(index, other, &import.path, &name.original).as_deref() == Some(file)
                });
            }
            imports
                && index
                    .references_in(other)
                    .any(|reference| reference.name == binding)
        })
        .map(|(other, _)| other.clone())
}

fn is_module_language(language: Language) -> bool {
    matches!(
        language,
        Language::Python | Language::TypeScript | Language::Tsx
    )
}

/// The file `from path import name` loads for `name`, where `name` is itself a module.
fn submodule(index: &Index, from: &Path, path: &str, name: &str) -> Option<PathBuf> {
    let package = path.rsplit('.').next().unwrap_or_default();
    let inner = if package.is_empty() {
        format!("{path}{name}")
    } else {
        format!("{path}.{name}")
    };
    index.resolve_import_path(from, &inner).filter(|module| {
        let folder = match module.file_name().is_some_and(|name| name == "__init__.py") {
            true => module.parent().and_then(Path::parent),
            false => module.parent(),
        };
        package.is_empty()
            || folder
                .and_then(Path::file_name)
                .is_some_and(|name| name == package)
    })
}

/// The first of these modules to do work when it loads, itself or through its imports.
fn working_module(
    index: &Index,
    modules: Vec<PathBuf>,
    seen: &mut BTreeSet<PathBuf>,
) -> Option<PathBuf> {
    for module in modules {
        let Some(info) = index.file(&module).filter(|_| seen.insert(module.clone())) else {
            continue;
        };
        if !is_module_language(info.language) {
            continue;
        }
        let Ok(source) = crate::vfs::read_to_string(&module) else {
            return Some(module);
        };
        let Ok(parsed) = Parsers::new().parse(info.language, &source) else {
            return Some(module);
        };
        if Evaluation::new(&parsed, &source, info.language).runs_on_load() {
            return Some(module);
        }
        let mut deeper = Vec::new();
        for import in &info.imports {
            deeper.extend(index.resolve_import_path(&module, &import.path));
            deeper.extend(
                import
                    .names
                    .iter()
                    .filter(|_| info.language == Language::Python)
                    .filter_map(|name| submodule(index, &module, &import.path, &name.original)),
            );
        }
        if let Some(found) = working_module(index, deeper, seen) {
            return Some(found);
        }
    }
    None
}

fn loading_reason(
    index: &Index,
    file: &Path,
    language: Language,
    path: &str,
    names: &[String],
    names_only: bool,
) -> Option<String> {
    if !is_module_language(language) {
        return None;
    }
    let mut modules = Vec::new();
    if !names_only {
        modules.extend(index.resolve_import_path(file, path));
    }
    if language == Language::Python {
        modules.extend(
            names
                .iter()
                .filter_map(|name| submodule(index, file, path, name)),
        );
    }
    let mut seen = BTreeSet::from([file.to_path_buf()]);
    let module = working_module(index, modules, &mut seen)?;
    Some(format!(
        "'{path}' stays because loading it runs code in {}",
        module.display()
    ))
}

/// Whether these imports can change places without changing what the program does.
fn can_reorder(index: &Index, file: &Path, language: Language, kept: &[&Statement]) -> bool {
    if !is_module_language(language) {
        return true;
    }
    let mut named: HashSet<&str> = HashSet::new();
    let mut plain: HashSet<&str> = HashSet::new();
    for statement in kept {
        let names_everything = statement.is_glob && !statement.explicit_binding;
        if names_everything || statement.bindings.is_empty() {
            return false;
        }
        for name in statement.bindings.iter().map(String::as_str) {
            if !statement.explicit_binding {
                plain.insert(name);
            } else if !named.insert(name) {
                return false;
            }
        }
        let (path, names) = (&statement.path, &statement.bindings);
        if loading_reason(index, file, language, path, names, false).is_some() {
            return false;
        }
    }
    named.is_disjoint(&plain)
}

fn rust_child_uses_binding(index: &Index, file: &Path, binding: &str) -> bool {
    let Some(parent) = file.parent() else {
        return false;
    };
    let stem = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let child_dir = match file.file_name().and_then(|name| name.to_str()) {
        Some("mod.rs") | Some("lib.rs") | Some("main.rs") => parent.to_path_buf(),
        _ if stem.is_empty() => return false,
        _ => parent.join(stem),
    };
    index.files().any(|(candidate, _)| {
        candidate.parent() == Some(child_dir.as_path())
            && index.references_in(candidate).any(|reference| {
                reference.name == binding
                    && reference.receiver.as_deref() == Some("super")
                    && reference.receiver_is_path
            })
    })
}

fn rust_binding_is_known_concrete_type(
    index: &Index,
    file: &Path,
    statement: &Statement,
    binding: &str,
) -> bool {
    let path = statement
        .named
        .iter()
        .find(|name| name.local == binding)
        .map(|name| name.path.as_str())
        .unwrap_or(statement.path.as_str());
    let Some((module, declared_name)) = path.rsplit_once("::") else {
        return false;
    };
    let Some(module_file) = index.resolve_import_path(file, module) else {
        return false;
    };
    let declared = index.find_symbols(declared_name, Some(&module_file));
    !declared.is_empty()
        && declared
            .iter()
            .all(|symbol| symbol.kind != SymbolKind::Trait)
}

/// Call `f` on `node` and every descendant, anonymous tokens included.
fn for_each_node(node: Node, mut f: impl FnMut(Node)) {
    let mut cursor = node.walk();
    loop {
        f(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

fn text_of<'a>(node: Node, source: &'a str) -> &'a str {
    &source[node.start_byte()..node.end_byte().min(source.len())]
}

/// Identifiers inside `{...}` in a comment, a JSDoc `@type {Foo}` or `@param {Foo} x`.
fn braced_identifiers(comment: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in comment.chars() {
        match ch {
            '{' => depth += 1,
            '}' => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
                depth = depth.saturating_sub(1);
            }
            _ if depth > 0 && (ch.is_alphanumeric() || ch == '_' || ch == '$') => current.push(ch),
            _ => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
        }
    }
    out.retain(|name| !name.chars().next().is_some_and(|c| c.is_ascii_digit()));
    out
}

/// The name a JSX pragma comment gives, e.g.
fn jsx_pragma_names(comment: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = comment;
    while let Some(at) = rest.find("@jsx") {
        rest = &rest[at + 1..];
        let mut words = rest.split_whitespace();
        let tag = words.next().unwrap_or_default();
        if !matches!(tag, "jsx" | "jsxFrag" | "jsxImportSource" | "jsxRuntime") {
            continue;
        }
        if let Some(word) = words.next() {
            let name: String = word
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                .collect();
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

/// Is a Go import path's last segment usable as the package name without seeing the package
/// clause?
fn go_binding_is_certain(path: &str) -> bool {
    let Some(last) = path.rsplit('/').find(|segment| !segment.is_empty()) else {
        return false;
    };
    let plain = !last.is_empty()
        && last.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !last.starts_with(|c: char| c.is_ascii_digit());
    let versioned = last.starts_with('v') && last[1..].chars().all(|c| c.is_ascii_digit());
    plain && !versioned
}

/// The package clause of an imported Go package, when the scan can see it.
fn workspace_package_name(index: &Index, import_path: &str) -> Option<String> {
    let wanted: Vec<&str> = import_path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    if wanted.is_empty() {
        return None;
    }

    let mut best = 0usize;
    let mut found: BTreeSet<String> = BTreeSet::new();
    for (file, info) in index.files() {
        if info.language != Language::Go {
            continue;
        }
        let Some(directory) = file.parent() else {
            continue;
        };
        let on_disk: Vec<String> = directory
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let agreed = (0..wanted.len().min(on_disk.len()))
            .take_while(|i| wanted[wanted.len() - 1 - i] == on_disk[on_disk.len() - 1 - i])
            .count();
        if agreed == 0 || agreed < best {
            continue;
        }
        if agreed > best {
            best = agreed;
            found.clear();
        }
        for id in &info.symbols {
            if let Some(symbol) = index.symbol(*id) {
                if symbol.kind == SymbolKind::Module {
                    found.insert(symbol.name.clone());
                }
            }
        }
    }

    (found.len() == 1).then(|| found.into_iter().next().expect("checked"))
}

/// One import statement the plan removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedImport {
    /// The module path as written.
    pub path: String,
    /// The local names the statement bound, none of which anything used.
    pub bindings: Vec<String>,
    pub span: Span,
    pub line: usize,
}

/// Work out how to organize the imports of one file.
pub fn plan(index: &Index, file: &Path) -> Result<ImportsPlan> {
    // The index first.
    index
        .file(file)
        .ok_or_else(|| anyhow::anyhow!("{} is not in the index", file.display()))?;
    let source = crate::vfs::read_to_string(file)?;
    plan_in(index, file, &source)
}

/// [`plan`] over source already held in memory.
pub(crate) fn plan_in(index: &Index, file: &Path, source: &str) -> Result<ImportsPlan> {
    plan_in_consulting(index, index, file, source)
}

/// [`plan_in`], with the trait caution asking a different index.
pub(crate) fn plan_in_consulting(
    index: &Index,
    oracle: &Index,
    file: &Path,
    source: &str,
) -> Result<ImportsPlan> {
    if let Some(info) = index.file(file) {
        crate::capabilities::record(
            crate::capabilities::Capability::OrganizeImports,
            info.language,
        );
    }
    let info = index
        .file(file)
        .ok_or_else(|| anyhow::anyhow!("{} is not in the index", file.display()))?;

    if let Some(reason) = why_not_organizable(info.language) {
        return Err(Refusal::Unsupported {
            operation: "organize imports".into(),
            language: info.language,
            because: reason,
        }
        .into());
    }

    if let Some(gap) = info.gaps.first() {
        return Err(Refusal::Declined {
            detail: format!(
                "refusing to organize imports in {}: {}, so a use hidden in the part that did \
             not reach the index could make a live import look unused",
                file.display(),
                gap.cause()
            ),
        }
        .into());
    }

    let line_index = LineIndex::new(source);
    let mut warnings = Vec::new();

    let parsed = Parsers::new().parse(info.language, source)?;
    let mut statements = statements(info.imports.iter(), source, info.language, &parsed);
    // A Go import binds the imported package's package clause.
    if info.language == Language::Go {
        for statement in &mut statements {
            if statement.explicit_binding {
                continue;
            }
            if let Some(package) = workspace_package_name(index, &statement.path) {
                statement.binding_certain = true;
                if !statement.bindings.contains(&package) {
                    statement.bindings.push(package);
                    statement.bindings.sort();
                }
            }
        }
    }
    if statements.is_empty() {
        return Ok(ImportsPlan {
            file: file.to_path_buf(),
            language: info.language,
            edits: EditSet::new(),
            warnings,
            removed: Vec::new(),
            sorted_blocks: 0,
            replacements: Vec::new(),
        });
    }

    // Every name used in the file, ignoring the import statements themselves, an
    // import naming `HashMap` is not a use of `HashMap`.
    let mut live: HashSet<&str> = HashSet::new();
    for reference_index in &info.references {
        let reference = &index.references[*reference_index];
        if statements.iter().any(|s| s.span.contains(reference.span)) {
            continue;
        }
        live.insert(reference.name.as_str());
    }

    let invisible = InvisibleUses::collect(info.language, &parsed, source, file);

    let mut removed = Vec::new();
    let mut drop_statement = vec![false; statements.len()];
    for (i, statement) in statements.iter().enumerate() {
        let position = line_index.line_col(statement.span.start, source);
        // A namespace import carries the glob flag for resolution's sake, yet it binds one
        // spelled-out name.
        if statement.is_glob && !statement.explicit_binding {
            warnings.push(Warning {
                kind: WarningKind::WeaklyResolved,
                file: file.to_path_buf(),
                line: position.line,
                col: position.col,
                detail: format!(
                    "'{}' is a glob import; nothing can enumerate what it binds, so it \
                     always stays",
                    statement.path
                ),
            });
            continue;
        }
        // A Go `import _ "embed"` is the one form that binds nothing on purpose.
        if statement.bindings.is_empty() && statement.binding_certain {
            warnings.push(Warning {
                kind: WarningKind::WeaklyResolved,
                file: file.to_path_buf(),
                line: position.line,
                col: position.col,
                detail: format!(
                    "'{}' binds no name; it carries side effects alone, so it always \
                     stays",
                    statement.path
                ),
            });
            continue;
        }
        if statement
            .bindings
            .iter()
            .any(|binding| live.contains(binding.as_str()))
        {
            continue;
        }
        // Nothing names it, which for some constructs means nothing *can* name it.
        let held =
            hold_back_reason(oracle, file, info.language, statement, &invisible).or_else(|| {
                statement
                    .named
                    .iter()
                    .filter(|name| name.path != statement.path)
                    .find_map(|name| {
                        let alone = Statement {
                            path: name.path.clone(),
                            bindings: vec![name.local.clone()],
                            named: vec![name.clone()],
                            ..statement.clone()
                        };
                        hold_back_reason(oracle, file, info.language, &alone, &invisible)
                    })
            });
        let held = held.or_else(|| {
            let mut paths = vec![statement.path.as_str()];
            paths.extend(statement.named.iter().map(|name| name.path.as_str()));
            paths.dedup();
            let names = &statement.bindings;
            paths
                .into_iter()
                .find_map(|path| loading_reason(oracle, file, info.language, path, names, false))
        });
        if let Some(detail) = held {
            warnings.push(Warning {
                kind: WarningKind::WeaklyResolved,
                file: file.to_path_buf(),
                line: position.line,
                col: position.col,
                detail,
            });
            continue;
        }
        drop_statement[i] = true;
        removed.push(RemovedImport {
            path: statement.path.clone(),
            bindings: statement.bindings.clone(),
            span: statement.span,
            line: position.line,
        });
    }

    // A statement may lose some of what it binds and keep the rest.
    let mut narrowed_statements: Vec<(usize, String)> = Vec::new();
    for (i, statement) in statements.iter().enumerate() {
        if drop_statement[i] || statement.is_glob || statement.named.len() < 2 {
            continue;
        }
        let dead: Vec<&NamedImport> = statement
            .named
            .iter()
            .filter(|name| !live.contains(name.local.as_str()))
            // A name this would hold back on its own stays here too.
            .filter(|name| {
                let alone = Statement {
                    path: name.path.clone(),
                    bindings: vec![name.local.clone()],
                    named: vec![(*name).clone()],
                    ..(*statement).clone()
                };
                hold_back_reason(oracle, file, info.language, &alone, &invisible).is_none()
                    && loading_reason(
                        oracle,
                        file,
                        info.language,
                        &name.path,
                        std::slice::from_ref(&name.local),
                        name.path == statement.path && info.language != Language::Python
                            || statement.named.iter().any(|other| {
                                other.path == name.path && live.contains(other.local.as_str())
                            }),
                    )
                    .is_none()
            })
            .collect();
        if dead.is_empty() || dead.len() == statement.named.len() {
            continue;
        }
        if let Some(text) = without_names(source, &parsed, statement, &dead) {
            narrowed_statements.push((i, text));
            let position = line_index.line_col(statement.span.start, source);
            if dead.iter().all(|name| name.path == statement.path) {
                removed.push(RemovedImport {
                    path: statement.path.clone(),
                    bindings: dead.iter().map(|n| n.local.clone()).collect(),
                    span: statement.span,
                    line: position.line,
                });
            } else {
                // Each clause of a plain Python `import a, b` names its own module.
                for name in &dead {
                    removed.push(RemovedImport {
                        path: name.path.clone(),
                        bindings: vec![name.local.clone()],
                        span: statement.span,
                        line: position.line,
                    });
                }
            }
        }
    }
    for (i, text) in narrowed_statements {
        statements[i].narrowed = Some(text);
    }

    let mut replacements: Vec<(Span, String)> = Vec::new();
    for (i, statement) in statements.iter().enumerate() {
        if drop_statement[i] {
            replacements.push((statement.lines, String::new()));
        } else if let Some(text) = &statement.narrowed {
            replacements.push((statement.lines, text.clone()));
        }
    }

    let mut edits = EditSet::new();
    let mut sorted_blocks = 0;

    for block in blocks(&statements) {
        let members = &statements[block.clone()];
        if members.iter().any(|s| !s.line_exclusive) {
            let position = line_index.line_col(members[0].span.start, source);
            warnings.push(Warning {
                kind: WarningKind::WeaklyResolved,
                file: file.to_path_buf(),
                line: position.line,
                col: position.col,
                detail: "an import here shares its line with other code; this left the \
                         block alone rather than risk moving that code"
                    .into(),
            });
            continue;
        }

        let region = Span::new(members[0].lines.start, members[members.len() - 1].lines.end);
        let kept: Vec<&Statement> = members
            .iter()
            .enumerate()
            .filter(|(i, _)| !drop_statement[block.start + i])
            .map(|(_, s)| s)
            .collect();

        let before = region.text(source);
        let ordered = if can_reorder(oracle, file, info.language, &kept) {
            sorted(&kept)
        } else {
            kept.clone()
        };
        let after = rebuild(&ordered, source, before.ends_with('\n'));
        if after == before {
            continue;
        }

        let reordered = kept
            .iter()
            .zip(&ordered)
            .any(|(original, sorted)| original.span != sorted.span);
        if reordered {
            sorted_blocks += 1;
        }

        let dropped = members.len() - kept.len();
        let reason = match (dropped, reordered) {
            (0, _) => "sort import block".to_string(),
            (n, false) => format!("remove {n} unused import(s)"),
            (n, true) => format!("remove {n} unused import(s) and sort the block"),
        };
        edits.add(file.to_path_buf(), Edit::new(region, after, reason));
    }

    warnings.sort_by(|a, b| {
        (a.kind.as_str(), &a.file, a.line, a.col).cmp(&(b.kind.as_str(), &b.file, b.line, b.col))
    });
    warnings.dedup();

    Ok(ImportsPlan {
        file: file.to_path_buf(),
        language: info.language,
        edits,
        warnings,
        removed,
        sorted_blocks,
        replacements,
    })
}

/// Does this language have import statements worth organizing?
pub fn why_not_organizable(language: Language) -> Option<&'static str> {
    if organizable(language) {
        return None;
    }
    Some(match language {
        Language::Css | Language::Scss | Language::Sass => {
            "CSS @import order is semantic. A later import's rules beat an earlier \
             one's in the cascade, and @import must precede all other rules, so \
             sorting or removing them would change which styles apply"
        }
        Language::Bash => {
            "`source` runs the other file instead of declaring a dependency on it, so \
             order carries meaning and a file sourced only for its side effects looks \
             unused"
        }
        Language::Lean => {
            "a Lean `import` brings a module's whole environment in rather than binding \
             names, so nothing here tells a live one from a dead one by the names a \
             file spells"
        }
        _ => "this language has no import statements to organize",
    })
}

pub fn organizable(language: Language) -> bool {
    matches!(
        language,
        Language::Rust
            | Language::Go
            | Language::Python
            | Language::TypeScript
            | Language::Tsx
            | Language::Zig
            | Language::Java
    )
}

/// One import statement, which may correspond to several [`Import`] records: a query
/// reports `use m::{a, b}` once per name, all sharing the statement's span.
#[derive(Debug, Clone)]
struct Statement {
    /// Bytes of the statement itself.
    span: Span,
    /// The whole lines the statement occupies, newline included.
    lines: Span,
    path: String,
    /// Local names the statement introduces.
    bindings: Vec<String>,
    is_glob: bool,
    /// True when nothing but this statement (and whitespace) is on those lines.
    line_exclusive: bool,
    /// True when the statement spells its local name out, so [`Statement::bindings`]
    /// is a reading and not a guess from the path.
    explicit_binding: bool,
    /// True when the bindings are known and not inferred from the import path.
    binding_certain: bool,
    /// Each name the statement spells out, with the bytes it occupies.
    named: Vec<NamedImport>,
    /// True when an attribute sits above the statement.
    guarded: bool,
    re_export: bool,
    /// Replacement text for [`Statement::lines`], where some of the names it binds went
    /// and the rest stayed.
    narrowed: Option<String>,
}

/// Where a span of the edited text sat before the edits.
fn before_the_edits(span: Span, edits: &[Edit]) -> Option<Span> {
    let mut shift: isize = 0;
    for edit in edits {
        let removed = edit.span.end.saturating_sub(edit.span.start) as isize;
        let written = edit.replacement.len() as isize;
        let ends_at = (edit.span.start as isize) + shift + written;
        if ends_at <= span.start as isize {
            shift += removed - written;
            continue;
        }
        // Overlapping, or after this span and therefore irrelevant.
        if (edit.span.start as isize) + shift < span.end as isize {
            return None;
        }
    }
    let start = (span.start as isize + shift).try_into().ok()?;
    let end = (span.end as isize + shift).try_into().ok()?;
    Some(Span::new(start, end))
}

/// The edits that drop imports a set of edits would leave with nothing naming them.
pub fn orphaned_by(index: &Index, edits: &EditSet) -> Result<(EditSet, Vec<Warning>)> {
    let mut out = EditSet::new();
    let mut kept = Vec::new();
    for (file, file_edits) in edits.iter() {
        let Some(info) = index.file(file) else {
            continue;
        };
        if why_not_organizable(info.language).is_some() {
            continue;
        }
        let Ok(before) = crate::vfs::read_to_string(file) else {
            continue;
        };
        let Ok(after) = crate::edit::apply_to_string(&before, file_edits) else {
            continue;
        };

        let (was_dead, warned_before): (Vec<Span>, Vec<String>) = plan_in(index, file, &before)
            .map(|plan| {
                (
                    plan.replacements
                        .into_iter()
                        .map(|(span, _)| span)
                        .collect(),
                    plan.warnings.iter().map(|w| w.detail.clone()).collect(),
                )
            })
            .unwrap_or_default();

        // The index still describes the file as it was, and the spans below index the text as
        // it will be.
        let snapshot = vec![(file.clone(), info.language, after.clone())];
        let Ok(reindexed) = Index::build_from_sources(&snapshot) else {
            continue;
        };
        let Ok(plan) = plan_in_consulting(&reindexed, index, file, &after) else {
            continue;
        };
        // An import the deletion orphaned that caution keeps anyway.
        for warning in plan.warnings {
            if !warned_before.contains(&warning.detail) {
                kept.push(Warning {
                    file: file.clone(),
                    ..warning
                });
            }
        }
        for (span, replacement) in plan.replacements {
            if was_dead.contains(&span) {
                continue;
            }
            // The span indexes the file as it will stand, and the edit set reaches the file
            // as it is.
            let Some(original) = before_the_edits(span, file_edits) else {
                continue;
            };
            out.add(
                file.clone(),
                Edit::new(
                    original,
                    replacement,
                    "an import nothing names any more".to_string(),
                ),
            );
        }
    }
    Ok((out, kept))
}

/// One name inside a statement that spells its names out.
#[derive(Debug, Clone)]
struct NamedImport {
    /// The name this binds locally, which is the alias where there is one.
    local: String,
    /// The bytes of the whole clause, `original as local` included.
    span: Span,
    /// The module path this one name comes from.
    path: String,
}

/// Collapse import records into statements, in source order.
fn is_import_keyword(text: &str, language: Language) -> bool {
    let keywords: &[&str] = match language {
        Language::Rust => &["use", "pub use"],
        Language::Go => &["import"],
        Language::Python => &["import", "from"],
        Language::TypeScript | Language::Tsx => &["import", "export"],
        Language::Zig => &["const"],
        _ => &[],
    };
    keywords.contains(&text)
}

fn statements<'a>(
    imports: impl Iterator<Item = &'a Import>,
    source: &str,
    language: Language,
    parsed: &Parsed,
) -> Vec<Statement> {
    let mut grouped: BTreeMap<Span, Vec<&Import>> = BTreeMap::new();
    for import in imports {
        grouped.entry(import.span).or_default().push(import);
    }

    let mut attributes: Vec<Span> = Vec::new();
    for_each_node(parsed.root(), |node| {
        if node.kind().contains("attribute") && !text_of(node, source).starts_with("#![") {
            attributes.push(Span::from(node));
        }
    });
    attributes.sort_by_key(|s| s.end);

    grouped
        .into_iter()
        .filter(|(span, _)| !span.is_empty() && span.end <= source.len())
        .map(|(span, records)| {
            let first = full_line_span(source, span.start);
            let last = full_line_span(source, span.end - 1);
            let lines = Span::new(first.start, last.end.max(first.end).max(span.end));
            let unguarded_lines = lines;
            let lines = with_attributes(source, lines, &attributes);
            let guarded = lines.start < unguarded_lines.start;
            // A statement owns its line if nothing but its own introducing keyword sits before
            // it.
            let before = source[first.start..span.start].trim();
            let line_exclusive = (before.is_empty() || is_import_keyword(before, language))
                && source[span.end..lines.end].trim().is_empty();

            let mut bindings = Vec::new();
            let mut named = Vec::new();
            for record in &records {
                bindings.extend(record.names.iter().map(|n| n.local.clone()));
                named.extend(record.names.iter().map(|n| NamedImport {
                    local: n.local.clone(),
                    span: n.span,
                    path: record.path.clone(),
                }));
                if let Some(alias) = &record.alias {
                    bindings.push(alias.clone());
                }
            }
            let explicit_binding = !bindings.is_empty();
            if bindings.is_empty() {
                bindings.extend(implicit_binding(&records[0].path, language));
            }
            // A plain Python `import a, b` arrives as one record per module and no name spans.
            if language == Language::Python {
                let plain = python_plain_names(parsed, span, source);
                if !plain.is_empty() {
                    bindings.extend(plain.iter().map(|name| name.local.clone()));
                    named = plain;
                }
            }
            // Go's `import _ "embed"` binds deliberately nothing.
            bindings.retain(|b| b != "_");
            bindings.sort();
            bindings.dedup();

            let path = records[0].path.clone();
            let binding_certain =
                explicit_binding || language != Language::Go || go_binding_is_certain(&path);
            let re_export = records.iter().any(|record| record.re_export)
                || (language == Language::Rust
                    && span.text(source).trim_start().starts_with("pub use "));

            Statement {
                span,
                lines,
                path,
                bindings,
                is_glob: records.iter().any(|r| r.is_glob),
                line_exclusive,
                explicit_binding,
                binding_certain,
                named,
                narrowed: None,
                guarded,
                re_export,
            }
        })
        .collect()
}

/// The clauses of a plain Python `import a, b as c`, one [`NamedImport`] each.
fn python_plain_names(parsed: &Parsed, statement: Span, source: &str) -> Vec<NamedImport> {
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(statement.start, statement.end)
    else {
        return Vec::new();
    };
    if node.kind() != "import_statement" {
        return Vec::new();
    }
    let mut cursor = node.walk();
    let mut out = Vec::new();
    for child in node.children_by_field_name("name", &mut cursor) {
        let clause = Span::from(child);
        match child.kind() {
            "dotted_name" => {
                let path = clause.text(source).to_string();
                let Some(local) = implicit_binding(&path, Language::Python) else {
                    continue;
                };
                out.push(NamedImport {
                    local,
                    span: clause,
                    path,
                });
            }
            "aliased_import" => {
                let (Some(name), Some(alias)) = (
                    child.child_by_field_name("name"),
                    child.child_by_field_name("alias"),
                ) else {
                    continue;
                };
                out.push(NamedImport {
                    local: Span::from(alias).text(source).to_string(),
                    span: clause,
                    path: Span::from(name).text(source).to_string(),
                });
            }
            _ => {}
        }
    }
    out
}

/// The name a whole-module import binds without naming it.
pub(crate) fn implicit_binding(path: &str, language: Language) -> Option<String> {
    let segment = match language {
        Language::Rust => path.rsplit("::").find(|segment| !segment.is_empty())?,
        Language::Python => path
            .trim_start_matches('.')
            .split('.')
            .find(|segment| !segment.is_empty())?,
        Language::Go => {
            let mut segments = path.split('/').filter(|segment| !segment.is_empty());
            let mut last = segments.next_back()?;
            // `example.com/mod/v2` is major-version suffixing: the package is `mod`.
            if last.starts_with('v') && last[1..].chars().all(|c| c.is_ascii_digit()) {
                last = segments.next_back()?;
            }
            // `gopkg.in/yaml.v2` spells the version onto the segment itself.
            last.split('.').next()?
        }
        _ => return None,
    };
    (!segment.is_empty()
        && segment.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !segment.starts_with(|c: char| c.is_ascii_digit()))
    .then(|| segment.to_string())
}

/// Split statements into runs of directly consecutive import lines.
fn with_attributes(source: &str, lines: Span, attributes: &[Span]) -> Span {
    let mut start = lines.start;
    loop {
        let attached = attributes.iter().rev().find(|attribute| {
            attribute.end <= start && source[attribute.end..start].trim().is_empty()
        });
        match attached {
            Some(attribute) if attribute.start < start => {
                start = full_line_span(source, attribute.start).start;
            }
            _ => return Span::new(start, lines.end),
        }
    }
}

fn blocks(statements: &[Statement]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..statements.len() {
        if statements[i].lines.start != statements[i - 1].lines.end {
            out.push(start..i);
            start = i;
        }
    }
    if !statements.is_empty() {
        out.push(start..statements.len());
    }
    out
}

fn sorted<'a>(statements: &[&'a Statement]) -> Vec<&'a Statement> {
    let mut out = statements.to_vec();
    out.sort_by(|a, b| (a.path != "__future__", &a.path).cmp(&(b.path != "__future__", &b.path)));
    out
}

/// Rebuild a block from the original bytes of the statements that survive.
fn whole_clause(parsed: &Parsed, name: Span, statement: Span) -> Span {
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(name.start, name.end)
    else {
        return name;
    };
    let mut widest = name;
    let mut current = Some(node);
    for _ in 0..3 {
        let Some(here) = current else { break };
        let span = Span::from(here);
        let names_one_import = here.kind().contains("specifier")
            || here.kind().contains("aliased")
            || here.kind().contains("as_clause");
        if names_one_import && span.start >= statement.start && span.end <= statement.end {
            widest = span;
        }
        current = here.parent();
    }
    widest
}

/// The statement's text with some of the names it binds taken out.
fn without_names(
    source: &str,
    parsed: &Parsed,
    statement: &Statement,
    dead: &[&NamedImport],
) -> Option<String> {
    let start = statement.lines.start;
    let mut text = statement.lines.text(source).to_string();

    let mut spans: Vec<Span> = dead
        .iter()
        .map(|name| whole_clause(parsed, name.span, statement.span))
        .collect();
    spans.sort_by_key(|span| std::cmp::Reverse(span.start));

    for span in spans {
        let (from, to) = (span.start.checked_sub(start)?, span.end.checked_sub(start)?);
        if to > text.len() || !text.is_char_boundary(from) || !text.is_char_boundary(to) {
            return None;
        }
        let mut cut_to = to;
        while text[cut_to..].starts_with(|c: char| c.is_whitespace()) {
            cut_to += text[cut_to..].chars().next()?.len_utf8();
        }
        let mut cut_from = from;
        if text[cut_to..].starts_with(',') {
            cut_to += 1;
            while text[cut_to..].starts_with(' ') {
                cut_to += 1;
            }
        } else {
            while text[..cut_from].ends_with(|c: char| c.is_whitespace()) {
                cut_from -= text[..cut_from].chars().next_back()?.len_utf8();
            }
            if !text[..cut_from].ends_with(',') {
                return None;
            }
            cut_from -= 1;
            cut_to = to;
        }
        text.replace_range(cut_from..cut_to, "");
    }
    Some(text)
}

fn rebuild(kept: &[&Statement], source: &str, trailing_newline: bool) -> String {
    let parts: Vec<String> = kept
        .iter()
        .map(|s| {
            let text = s
                .narrowed
                .as_deref()
                .unwrap_or_else(|| s.lines.text(source));
            text.strip_suffix('\n').unwrap_or(text).to_string()
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let mut out = parts.join("\n");
    if trailing_newline {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implicit_bindings_only_where_the_language_has_them() {
        assert_eq!(
            implicit_binding("std::fmt", Language::Rust),
            Some("fmt".into())
        );
        assert_eq!(
            implicit_binding("net/http", Language::Go),
            Some("http".into())
        );
        // A major-version suffix is not a package name, and `gopkg.in` writes the
        // version onto the segment itself.
        assert_eq!(
            implicit_binding("example.com/mod/v2", Language::Go),
            Some("mod".into())
        );
        assert_eq!(
            implicit_binding("gopkg.in/yaml.v2", Language::Go),
            Some("yaml".into())
        );
        // Python's `import a.b` binds `a`; `b` is only ever reached through it.
        assert_eq!(
            implicit_binding("os.path", Language::Python),
            Some("os".into())
        );
        // A TS side-effect import binds nothing, so no name may be invented for it.
        assert_eq!(implicit_binding("./polyfills", Language::TypeScript), None);
        // A path segment that is not an identifier cannot be a binding.
        assert_eq!(implicit_binding("zed::*", Language::Rust), None);
    }

    #[test]
    fn organizable_languages_match_the_ones_with_import_declarations() {
        for language in [
            Language::Rust,
            Language::Go,
            Language::Python,
            Language::TypeScript,
            Language::Tsx,
            Language::Zig,
        ] {
            assert!(organizable(language), "{language} has imports to organize");
        }
        for language in [
            Language::Css,
            Language::Scss,
            Language::Html,
            Language::Xml,
            Language::Markdown,
            Language::Yaml,
            Language::Helm,
            Language::Hcl,
            Language::Bash,
        ] {
            assert!(!organizable(language), "{language} must refuse");
        }
    }
}
