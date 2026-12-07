use super::{Edit, Index, Language, MovePlan, Path, Refusal, Result, Span, Symbol, SymbolKind};
use std::collections::BTreeSet;
use tree_sitter::Node;

fn refuse(detail: &str) -> anyhow::Error {
    Refusal::Declined {
        detail: format!("namespace-preserving TypeScript move {detail}"),
    }
    .into()
}

fn explicit_js(path: &str) -> Result<bool> {
    let relative = path.starts_with("./") || path.starts_with("../");
    match (
        relative,
        Path::new(path).extension().and_then(|ext| ext.to_str()),
    ) {
        (true, Some("js")) => Ok(true),
        (true, None) => Ok(false),
        _ => Err(refuse(
            "needs a relative namespace import with no extension or .js",
        )),
    }
}

fn forwarded_module(source: &Path, destination: &Path, js: bool) -> Result<String> {
    let dir = source
        .parent()
        .ok_or_else(|| refuse("needs a source directory"))?;
    let stem = destination
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
        .ok_or_else(|| refuse("needs a simple module name"))?;
    if source.extension().and_then(|ext| ext.to_str()) != Some("ts")
        || destination.extension().and_then(|ext| ext.to_str()) != Some("ts")
        || source
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".d.ts"))
        || destination.parent() != Some(dir)
    {
        return Err(refuse("needs a new sibling .ts file"));
    }
    let siblings = crate::vfs::read_dir_bounded(dir, 4096)?;
    if siblings.iter().any(|path| path == destination) {
        return Err(refuse("needs a new sibling .ts file"));
    }
    let prefix = format!("{stem}.");
    if siblings
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .any(|name| {
            name.eq_ignore_ascii_case(stem)
                || name
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(&prefix))
        })
    {
        return Err(refuse("found an ambiguous destination module name"));
    }
    Ok(if js {
        format!("./{stem}.js")
    } else {
        format!("./{stem}")
    })
}

fn any_node<'tree>(node: Node<'tree>, mut predicate: impl FnMut(Node<'tree>) -> bool) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if predicate(node) {
            return true;
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    false
}

fn has_child(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).any(|child| child.kind() == kind);
    found
}

fn closed_function(function: Node<'_>, name: &str, source: &str) -> bool {
    let Some(parameters) = function.child_by_field_name("parameters") else {
        return false;
    };
    let mut locals = BTreeSet::from([name]);
    let mut cursor = parameters.walk();
    for parameter in parameters.named_children(&mut cursor) {
        if parameter.kind() == "comment" {
            continue;
        }
        let Some(pattern) = parameter.child_by_field_name("pattern") else {
            return false;
        };
        if parameter.kind() != "required_parameter"
            || pattern.kind() != "identifier"
            || has_child(parameter, "=")
        {
            return false;
        }
        locals.insert(Span::from(pattern).text(source));
    }

    !any_node(function, |node| match node.kind() {
        "identifier" => !locals.contains(Span::from(node).text(source)),
        "function_declaration"
        | "formal_parameters"
        | "required_parameter"
        | "type_annotation"
        | "predefined_type"
        | "statement_block"
        | "return_statement"
        | "parenthesized_expression"
        | "binary_expression"
        | "unary_expression"
        | "ternary_expression"
        | "number"
        | "string"
        | "string_fragment"
        | "escape_sequence"
        | "true"
        | "false"
        | "null"
        | "comment" => false,
        _ => true,
    })
}

pub(super) fn plan(
    index: &Index,
    sym: &Symbol,
    destination: &Path,
    source: &str,
    barrels: &[std::path::PathBuf],
) -> Result<Option<MovePlan>> {
    if !sym.exported || !matches!(sym.language, Language::TypeScript | Language::Tsx) {
        return Ok(None);
    }
    let mut specifiers = barrels.iter().flat_map(|file| {
        index
            .file(file)
            .into_iter()
            .flat_map(|info| &info.imports)
            .filter_map(move |import| {
                (super::re_exports_under_one_name(import)
                    && index.resolve_import_path(file, &import.path).as_deref()
                        == Some(sym.file.as_path()))
                .then_some(import.path.as_str())
            })
    });
    let Some(first) = specifiers.next() else {
        return Ok(None);
    };
    let js = explicit_js(first)?;
    for path in specifiers {
        if explicit_js(path)? != js {
            return Err(refuse("found mixed namespace import spellings"));
        }
    }

    let module = forwarded_module(&sym.file, destination, js)?;
    let parsed = crate::parse::Parsers::new().parse(sym.language, source)?;
    let root = parsed.root();
    let bad_export = || refuse("needs an ordinary named top-level function export");
    let function = root
        .descendant_for_byte_range(sym.name_span.start, sym.name_span.end)
        .and_then(|name| name.parent())
        .filter(|node| node.kind() == "function_declaration" && !has_child(*node, "async"))
        .ok_or_else(bad_export)?;
    let export = function
        .parent()
        .filter(|node| {
            node.kind() == "export_statement"
                && node.parent() == Some(root)
                && !has_child(*node, "default")
        })
        .ok_or_else(bad_export)?;
    if parsed.has_errors() || sym.kind != SymbolKind::Function || sym.name.contains('\\') {
        return Err(bad_export());
    }

    let span = Span::from(export);
    if !closed_function(function, &sym.name, source) {
        return Err(refuse(
            "cannot exclude a module dependency or unchecked syntax in the function",
        ));
    }
    if any_node(root, |node| {
        matches!(
            node.kind(),
            "identifier"
                | "type_identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) && !span.contains(Span::from(node))
            && {
                let name = Span::from(node).text(source);
                name == sym.name || name == "eval" || name.contains('\\')
            }
    }) {
        return Err(refuse("cannot preserve a local use of the exported name"));
    }

    let mut plan = MovePlan::new(sym, destination);
    plan.edits.add(
        sym.file.clone(),
        Edit::new(
            span,
            format!("export {{ {} }} from '{module}';", sym.name),
            format!("preserve the public export of {}", sym.name),
        ),
    );
    plan.edits.add(
        destination.to_path_buf(),
        Edit::new(
            Span::new(0, 0),
            format!("{}\n", span.text(source)),
            format!("move {} in", sym.name),
        ),
    );
    Ok(Some(plan))
}
