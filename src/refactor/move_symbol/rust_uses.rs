//! The `use` lines a Rust item needs in its new module.

use super::safety::{captured_names, Code};
use super::{CrateModule, Span};
use crate::refactor::blocks::{every, is_name, named};
use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Use {
    pub(super) path: String,
    pub(super) local: String,
}

impl Use {
    fn line(&self, for_its_methods: bool) -> String {
        let last = self.path.rsplit("::").next().unwrap_or_default();
        if self.local == "*" {
            format!("use {}::*;\n", self.path)
        } else if for_its_methods || self.local == "_" {
            format!("use {} as _;\n", self.path)
        } else if last == self.local {
            format!("use {};\n", self.path)
        } else {
            format!("use {} as {};\n", self.path, self.local)
        }
    }
}

fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path) {
        (true, _) => path.to_owned(),
        (false, "self") => prefix.to_owned(),
        (false, _) => format!("{prefix}::{path}"),
    }
}

fn flatten(code: &Code, node: Node<'_>, prefix: &str, found: &mut Vec<Use>) {
    let last = |path: &str| path.rsplit("::").next().unwrap_or_default().to_owned();
    match node.kind() {
        "use_list" => {
            for child in named(node) {
                flatten(code, child, prefix, found);
            }
        }
        "scoped_use_list" => {
            let path = node.child_by_field_name("path");
            let prefix = path.map_or(prefix.to_owned(), |path| join(prefix, code.text(path)));
            if let Some(list) = node.child_by_field_name("list") {
                flatten(code, list, &prefix, found);
            }
        }
        "use_as_clause" => {
            let path = node.child_by_field_name("path").map(|n| code.text(n));
            let alias = node.child_by_field_name("alias").map(|n| code.text(n));
            found.push(Use {
                path: join(prefix, path.unwrap_or_default()),
                local: alias.unwrap_or("_").to_owned(),
            });
        }
        "use_wildcard" => {
            let path = code.text(node).trim_end_matches('*').trim_end_matches("::");
            found.push(Use {
                path: join(prefix, path),
                local: "*".to_owned(),
            });
        }
        _ => {
            let path = join(prefix, code.text(node));
            found.push(Use {
                local: last(&path),
                path,
            });
        }
    }
}

pub(super) fn uses(code: &Code, module: &CrateModule) -> Vec<Use> {
    let root = named(code.parsed.root());
    let modules: BTreeSet<&str> = root
        .iter()
        .filter(|node| node.kind() == "mod_item")
        .filter_map(|node| node.child_by_field_name("name"))
        .map(|name| code.text(name))
        .collect();
    let mut found = Vec::new();
    for node in &root {
        if node.kind() == "use_declaration" {
            if let Some(argument) = node.child_by_field_name("argument") {
                flatten(code, argument, "", &mut found);
            }
        }
    }
    for used in &mut found {
        let mut at = module.clone();
        let mut rest = used.path.as_str();
        let first = rest.split("::").next().unwrap_or_default();
        if modules.contains(first) {
            used.path = format!("{}::{rest}", at.use_prefix());
            continue;
        }
        if !matches!(first, "self" | "super") {
            continue;
        }
        while let Some((step, after)) = rest.split_once("::") {
            match step {
                "super" => drop(at.path.pop()),
                "self" => {}
                _ => break,
            }
            rest = after;
        }
        used.path = match rest {
            "super" | "self" => {
                if rest == "super" {
                    at.path.pop();
                }
                at.use_prefix()
            }
            _ => format!("{}::{rest}", at.use_prefix()),
        };
    }
    found
}

fn words(code: &Code, region: Option<Span>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for node in every(code.parsed.root()) {
        let mut around = Some(node);
        let mut imported = false;
        while let Some(current) = around {
            imported |= current.kind() == "use_declaration";
            around = current.parent();
        }
        if imported || region.is_some_and(|region| !region.contains(Span::from(node))) {
            continue;
        }
        if node.kind().contains("string") {
            found.extend(captured_names(code.text(node)));
        }
        if is_name(node.kind()) {
            found.insert(code.text(node).to_owned());
        }
    }
    found
}

pub(super) fn carried(
    code: &Code,
    from: &CrateModule,
    landing: Option<&Code>,
    to: &CrateModule,
    region: Span,
) -> String {
    let moved = words(code, Some(region));
    let everywhere = words(code, None);
    let calls_methods = every(code.parsed.root()).into_iter().any(|node| {
        region.contains(Span::from(node))
            && (node.kind() == "field_identifier"
                || node.kind() == "macro_invocation" && code.text(node).starts_with("write"))
    });
    let there = landing.map(|landing| uses(landing, to)).unwrap_or_default();
    let home = format!("{}::", to.use_prefix());
    let mut lines = String::new();
    for used in uses(code, from) {
        let for_its_methods = !everywhere.contains(&used.local) && used.local != "*";
        let wanted =
            moved.contains(&used.local) || used.local == "*" || for_its_methods && calls_methods;
        let known = there.iter().any(|other| other.path == used.path)
            || used
                .path
                .strip_prefix(&home)
                .is_some_and(|rest| !rest.contains("::"));
        let itself = used.local == "*" && used.path == to.use_prefix();
        if wanted && !known && !itself {
            let line = used.line(for_its_methods);
            if !lines.contains(&line) {
                lines.push_str(&line);
            }
        }
    }
    lines
}

pub(super) fn insertion_point(code: &Code) -> usize {
    let mut point = 0;
    let mut cursor = code.parsed.root().walk();
    for node in code.parsed.root().named_children(&mut cursor) {
        let text = code.text(node);
        let comment = node.kind().contains("comment");
        let header = matches!(
            node.kind(),
            "inner_attribute_item" | "use_declaration" | "extern_crate_declaration"
        ) || text.starts_with("//!")
            || text.starts_with("/*!");
        if header {
            let end = code.source[..node.end_byte()].trim_end().len();
            point = code.source[end..]
                .find('\n')
                .map_or(code.source.len(), |at| end + at + 1);
        } else if !comment {
            break;
        }
    }
    point
}
