//! Stitching references across the code/config boundary.

use crate::helm;
use crate::index::Index;
use crate::lang::Language;
use crate::model::{Confidence, Symbol, SymbolKind};
use crate::parse::Parsers;
use crate::span::{LineIndex, Span};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod lists;
mod reads;

/// One end-to-end route from configuration into code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain {
    /// The environment variable's name, as declared in the manifest.
    pub env_var: String,
    /// Where the manifest declares it.
    pub declared_in: PathBuf,
    pub declared_line: usize,
    /// The `.Values` path supplying its value, when a template action supplies one.
    pub values_path: Option<Vec<String>>,
    /// Where that path is defined in a values file, when it is.
    pub values_file: Option<PathBuf>,
    /// The template conditional the declaration sits under, when it sits under one.
    pub conditional_on: Option<String>,
    /// Every place the program reads the variable.
    pub reads: Vec<EnvRead>,
}

impl Chain {
    /// A chain nothing reads is configuration with no consumer.
    pub fn is_orphaned(&self) -> bool {
        self.reads.is_empty()
    }

    /// Languages the chain spans, manifest included.
    pub fn languages(&self) -> Vec<Language> {
        let mut langs: Vec<Language> = self.reads.iter().map(|r| r.language).collect();
        langs.push(Language::Helm);
        langs.sort();
        langs.dedup();
        langs
    }
}

/// A place in the program that reads an environment variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvRead {
    pub file: PathBuf,
    pub line: usize,
    pub language: Language,
    /// The call or access as written.
    pub text: String,
    /// Always name-only: the link is a string.
    pub confidence: Confidence,
}

/// Find every configuration-to-code chain in the workspace.
pub fn chains(index: &Index) -> Result<Vec<Chain>> {
    crate::capabilities::record_workspace(crate::capabilities::Capability::Stitch, index);
    Ok(analyze_with(
        index,
        &|path| crate::vfs::read_to_string(path).ok(),
        &|_| true,
    )?
    .chains)
}

pub struct Analysis {
    pub chains: Vec<Chain>,
    pub reads: Vec<NamedRead>,
    pub gaps: Vec<(PathBuf, String)>,
}

pub fn analyze_snapshot(index: &Index, sources: &BTreeMap<PathBuf, String>) -> Result<Analysis> {
    let mut accepted = BTreeMap::new();
    let mut gaps = Vec::new();
    let parsers = Parsers::new();
    for (path, info) in index.files() {
        if !matches!(info.language, Language::Helm | Language::Yaml)
            && !reads_environment(info.language)
        {
            continue;
        }
        let Some(source) = sources.get(path) else {
            gaps.push((
                path.clone(),
                "source is absent from the captured inputs.".into(),
            ));
            continue;
        };
        if index.content_hash(path) != Some(crate::index::content_hash_of(source)) {
            gaps.push((
                path.clone(),
                "captured source does not match the indexed content hash.".into(),
            ));
            continue;
        }
        match parsers.parse(info.language, source) {
            Ok(parsed) if !parsed.has_errors() => {
                accepted.insert(path.clone(), source);
            }
            _ => {
                gaps.push((
                    path.clone(),
                    "the parser could not read this file cleanly.".into(),
                ));
            }
        }
    }
    let mut analysis = analyze_with(
        index,
        &|path| accepted.get(path).map(|s| (*s).clone()),
        &|path| accepted.contains_key(path),
    )?;
    analysis.gaps = gaps;
    Ok(analysis)
}

fn analyze_with(
    index: &Index,
    read: &impl Fn(&Path) -> Option<String>,
    available: &impl Fn(&Path) -> bool,
) -> Result<Analysis> {
    let mut declarations = env_declarations(index, read, available)?;
    declarations.extend(compose_declarations(index, read)?);
    let reads = env_reads(index, read)?;

    let mut chains: Vec<Chain> = Vec::new();
    for declaration in declarations {
        let matching: Vec<EnvRead> = reads
            .iter()
            .filter(|r| r.name == declaration.name)
            .map(|r| r.read.clone())
            .collect();

        let values_file = declaration
            .values_path
            .as_ref()
            .and_then(|path| values_file_defining(index, &declaration.file, path, available));

        chains.push(Chain {
            env_var: declaration.name,
            declared_in: declaration.file,
            declared_line: declaration.line,
            values_path: declaration.values_path,
            values_file,
            conditional_on: declaration.conditional_on,
            reads: matching,
        });
    }

    chains.sort_by(|a, b| a.env_var.cmp(&b.env_var));
    chains.dedup();
    Ok(Analysis {
        chains,
        reads,
        gaps: Vec::new(),
    })
}

/// The chains touching one environment variable.
pub fn for_variable(index: &Index, name: &str) -> Result<Vec<Chain>> {
    Ok(chains(index)?
        .into_iter()
        .filter(|c| c.env_var == name)
        .collect())
}

/// An environment variable declared by a manifest.
struct Declaration {
    name: String,
    file: PathBuf,
    line: usize,
    values_path: Option<Vec<String>>,
    conditional_on: Option<String>,
}

/// Environment variables declared in Helm templates and plain manifests.
fn env_declarations(
    index: &Index,
    read: &impl Fn(&Path) -> Option<String>,
    available: &impl Fn(&Path) -> bool,
) -> Result<Vec<Declaration>> {
    let parsers = Parsers::new();
    let mut found = Vec::new();

    for (path, info) in index.files() {
        if !matches!(info.language, Language::Helm | Language::Yaml) {
            continue;
        }
        if chart_values(index, path) {
            continue;
        }
        let Some(source) = read(path) else {
            continue;
        };
        let parsed = parsers.parse(info.language, &source)?;
        let template = helm::Template::of(&source, &parsed);
        let line_index = LineIndex::new(&source);

        let keys: Vec<&Symbol> = info
            .symbols
            .iter()
            .filter_map(|id| index.symbol(*id))
            .filter(|s| s.kind == SymbolKind::Key)
            .collect();

        for name_key in keys.iter().filter(|s| s.name == "name") {
            if !under_env_list(&keys, name_key) {
                continue;
            }
            let Some(variable) = value_of(name_key, &source) else {
                continue;
            };
            if variable.is_empty() {
                continue;
            }
            let line = line_index.line_col(name_key.name_span.start, &source).line;

            let values = value_keys(&keys, name_key, source.len());
            if variable.contains("{{") {
                let conditional_on = describe(&template.conditions_at(name_key.name_span.start));
                let place = Place {
                    template: &template,
                    lines: &line_index,
                    source: &source,
                };
                for (name, values_path) in
                    place.ranged(index, path, name_key, &values, read, available)
                {
                    found.push(Declaration {
                        name,
                        file: path.clone(),
                        line,
                        values_path,
                        conditional_on: conditional_on.clone(),
                    });
                }
                continue;
            }
            if values.is_empty() {
                // `valueFrom:`, or a variable whose value the manifest does not set.
                found.push(Declaration {
                    name: variable,
                    file: path.clone(),
                    line,
                    values_path: None,
                    conditional_on: describe(&template.conditions_at(name_key.name_span.start)),
                });
                continue;
            }

            // Each `value:` is a branch: `{{ if }}` around one of them means this entry has
            // several possible values.
            for value_key in values {
                found.push(Declaration {
                    name: variable.clone(),
                    file: path.clone(),
                    line,
                    values_path: templated_values_path(&template, &line_index, &source, value_key),
                    conditional_on: describe(&template.conditions_at(value_key.name_span.start)),
                });
            }
        }

        for (at, action) in template.actions.iter().enumerate() {
            let pours = action.kind == helm::ActionKind::Expression
                && action.functions.iter().any(|called| called == "toYaml");
            if !pours || !lists::under_env(&keys, action, &line_index, &source) {
                continue;
            }
            let whole = action
                .refs
                .first()
                .and_then(|reference| match reference.root {
                    helm::RefRoot::Dot => template.dot_path(at),
                    _ => template.values_path_of(at, reference),
                });
            let Some(whole) = whole.filter(|whole| !whole.is_empty()) else {
                continue;
            };
            let defined = values_file_defining(index, path, &whole, available);
            let Some(values) = defined.and_then(|defined| read(&defined)) else {
                continue;
            };
            let line = line_index.line_col(action.span.start, &source).line;
            let conditional_on = describe(&template.conditions_at(action.span.start));
            for (name, values_path) in lists::entries(&values, &whole, true) {
                found.push(Declaration {
                    name,
                    file: path.clone(),
                    line,
                    values_path,
                    conditional_on: conditional_on.clone(),
                });
            }
        }
    }
    Ok(found)
}

/// Environment variables set by a docker-compose file.
fn compose_declarations(
    index: &Index,
    read: &impl Fn(&Path) -> Option<String>,
) -> Result<Vec<Declaration>> {
    let mut found = Vec::new();

    for (path, info) in index.files() {
        if !matches!(info.language, Language::Helm | Language::Yaml) {
            continue;
        }
        let keys: Vec<&Symbol> = info
            .symbols
            .iter()
            .filter_map(|id| index.symbol(*id))
            .filter(|s| s.kind == SymbolKind::Key)
            .collect();
        let has_top_level_services = keys
            .iter()
            .any(|s| s.name == "services" && s.qualifier.is_none());
        if !has_top_level_services {
            continue;
        }
        let environments: Vec<&&Symbol> = keys.iter().filter(|s| s.name == "environment").collect();
        if environments.is_empty() {
            continue;
        }
        let Some(source) = read(path) else {
            continue;
        };
        let line_index = LineIndex::new(&source);

        for key in keys
            .iter()
            .filter(|s| s.qualifier.as_deref() == Some("environment"))
        {
            found.push(Declaration {
                name: key.name.clone(),
                file: path.clone(),
                line: line_index.line_col(key.name_span.start, &source).line,
                values_path: None,
                conditional_on: None,
            });
        }

        // The list form: `- APP_MODE=x`, and the bare passthrough `- APP_MODE`.
        for environment in &environments {
            let block = environment.full_span.text(&source);
            for (offset, name) in list_environment_entries(block) {
                let at = environment.full_span.start + offset;
                found.push(Declaration {
                    name,
                    file: path.clone(),
                    line: line_index.line_col(at, &source).line,
                    values_path: None,
                    conditional_on: None,
                });
            }
        }
    }
    Ok(found)
}

/// The `(offset, name)` of each `- NAME=value` or bare `- NAME` entry in an
/// `environment:` block's text.
fn list_environment_entries(block: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in block.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(entry) = trimmed.strip_prefix("- ") {
            let entry = entry.trim().trim_matches(['"', '\'']);
            let name = entry.split('=').next().unwrap_or_default().trim();
            let named_like_a_variable = !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit());
            if named_like_a_variable {
                out.push((offset + (line.len() - trimmed.len()), name.to_string()));
            }
        }
        offset += line.len();
    }
    out
}

/// The `value:` keys belonging to one `name:` entry of an `env:` list.
fn value_keys<'a>(keys: &[&'a Symbol], name_key: &Symbol, end_of_file: usize) -> Vec<&'a Symbol> {
    let next_entry = keys
        .iter()
        .filter(|s| s.name == "name" && s.qualifier == name_key.qualifier)
        .map(|s| s.full_span.start)
        .filter(|start| *start > name_key.full_span.start)
        .min()
        .unwrap_or(end_of_file);
    keys.iter()
        .copied()
        .filter(|s| s.name == "value" && s.qualifier == name_key.qualifier)
        .filter(|s| s.full_span.start >= name_key.full_span.end && s.full_span.start < next_entry)
        .collect()
}

struct Place<'a> {
    template: &'a helm::Template,
    lines: &'a LineIndex,
    source: &'a str,
}

impl Place<'_> {
    fn written_after(&self, key: &Symbol) -> Vec<&helm::Ref> {
        let line = self.lines.line_col(key.name_span.start, self.source).line;
        let Some(whole) = self.lines.line_span(line) else {
            return Vec::new();
        };
        let after = Span::new(key.name_span.end, whole.end.max(key.name_span.end));
        let actions = self.template.actions_in(after);
        let refs = actions.into_iter().flat_map(|(_, action)| &action.refs);
        refs.collect()
    }

    fn named(&self, key: &Symbol) -> Vec<&str> {
        let mut names = Vec::new();
        for reference in self.written_after(key) {
            if let (helm::RefRoot::Variable(name), true) =
                (&reference.root, reference.path.is_empty())
            {
                names.push(name.as_str());
            }
        }
        names
    }

    fn field(&self, key: &Symbol, item: Option<&str>, name: &str) -> bool {
        self.written_after(key).into_iter().any(|reference| {
            let rooted = match &reference.root {
                helm::RefRoot::Context => true,
                helm::RefRoot::Variable(held) => item == Some(held.as_str()),
                _ => false,
            };
            rooted && reference.path == [name]
        })
    }

    fn ranged(
        &self,
        index: &Index,
        file: &Path,
        name_key: &Symbol,
        values: &[&Symbol],
        read: &impl Fn(&Path) -> Option<String>,
        available: &impl Fn(&Path) -> bool,
    ) -> Vec<(String, Option<Vec<String>>)> {
        let guards = self.template.guards_at(name_key.name_span.start);
        let Some(guard) = guards
            .iter()
            .rev()
            .find(|guard| guard.kind == helm::RegionKind::Range)
        else {
            return Vec::new();
        };
        let open = self.template.regions[guard.region].open;
        let opener = &self.template.actions[open];
        let helm::ActionKind::Range { variables, .. } = &opener.kind else {
            return Vec::new();
        };
        let path = opener
            .refs
            .iter()
            .find_map(|reference| self.template.values_path_of(open, reference));
        let Some(path) = path.filter(|path| !path.is_empty()) else {
            return Vec::new();
        };
        let Some(defined) = values_file_defining(index, file, &path, available) else {
            return Vec::new();
        };
        let item = variables.last().map(String::as_str);
        if self.field(name_key, item, "name") {
            let supplied = values.iter().any(|one| self.field(one, item, "value"));
            let listed = read(&defined).map(|text| lists::entries(&text, &path, supplied));
            return listed.unwrap_or_default();
        }
        let [key, value] = variables.as_slice() else {
            return Vec::new();
        };
        if self.named(name_key) != [key.as_str()] {
            return Vec::new();
        }
        let keys: Vec<&Symbol> = index
            .files()
            .filter(|(at, _)| **at == defined)
            .flat_map(|(_, info)| info.symbols.iter())
            .filter_map(|id| index.symbol(*id))
            .filter(|symbol| symbol.kind == SymbolKind::Key)
            .collect();
        let supplied = values
            .iter()
            .any(|one| self.named(one).contains(&value.as_str()));
        let mut found = Vec::new();
        for map in keys.iter().filter(|one| at_path(&keys, one, &path)) {
            for entry in keys.iter().filter(|one| one.container == Some(map.id)) {
                let mut whole = path.clone();
                whole.push(entry.name.clone());
                found.push((entry.name.clone(), supplied.then_some(whole)));
            }
        }
        found
    }
}

fn at_path(keys: &[&Symbol], key: &Symbol, path: &[String]) -> bool {
    let Some((last, before)) = path.split_last() else {
        return false;
    };
    let parent = keys.iter().find(|one| Some(one.id) == key.container);
    key.name == *last
        && match (parent, before.is_empty()) {
            (None, top) => top,
            (Some(_), true) => false,
            (Some(parent), false) => at_path(keys, parent, before),
        }
}

/// The `.Values` path a `value:` takes its content from.
fn templated_values_path(
    template: &helm::Template,
    lines: &LineIndex,
    source: &str,
    value_key: &Symbol,
) -> Option<Vec<String>> {
    let line = lines.line_col(value_key.name_span.start, source).line;
    let line_span = lines.line_span(line)?;
    let after_key = Span::new(
        value_key.name_span.end,
        line_span.end.max(value_key.name_span.end),
    );
    template
        .actions_in(after_key)
        .into_iter()
        // A control action on the line decides which text renders; it does not
        // supply the value itself.
        .filter(|(_, action)| action.kind.opens_region().is_none())
        .flat_map(|(index, _)| template.values_paths_of(index))
        .next()
}

/// The conditions guarding a point, as one phrase.
fn describe(guards: &[helm::Guard]) -> Option<String> {
    (!guards.is_empty()).then(|| {
        guards
            .iter()
            .map(helm::Guard::describe)
            .collect::<Vec<_>>()
            .join(" and ")
    })
}

fn chart_values(index: &Index, file: &Path) -> bool {
    let name = file.file_name().and_then(|name| name.to_str());
    let chart = file.with_file_name("Chart.yaml");
    name.is_some_and(|name| name.starts_with("values")) && index.file(&chart).is_some()
}

/// Is this key inside an `env:` sequence?
fn under_env_list(keys: &[&Symbol], key: &Symbol) -> bool {
    // The extractor qualifies a nested key by its parent, and an `env:` list's entries qualify
    // as `env`.
    let parent = keys.iter().find(|one| Some(one.id) == key.container);
    key.qualifier.as_deref() == Some("env") || parent.is_some_and(|parent| parent.name == "env")
}

/// The scalar written after a key's colon.
fn value_of(key: &Symbol, source: &str) -> Option<String> {
    let line = source[key.name_span.end..]
        .lines()
        .next()
        .unwrap_or_default();
    let after = line.find(':').map(|i| &line[i + 1..])?;
    Some(after.trim().trim_matches(['"', '\'']).to_string())
}

/// The values file defining a `.Values` path, searched from the template outwards.
fn values_file_defining(
    index: &Index,
    template: &Path,
    path: &[String],
    available: &impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let leaf = path.last()?;
    let mut dir = template.parent();
    while let Some(current) = dir {
        for (file, info) in index.files() {
            if file.parent() != Some(current) || !available(file) {
                continue;
            }
            let is_values = file
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("values"));
            if !is_values {
                continue;
            }
            let defines = info
                .symbols
                .iter()
                .filter_map(|id| index.symbol(*id))
                .any(|s| s.kind == SymbolKind::Key && &s.name == leaf);
            if defines {
                return Some(file.clone());
            }
        }
        dir = current.parent();
    }
    None
}

/// A read of an environment variable found in program source.
pub struct NamedRead {
    pub name: String,
    pub read: EnvRead,
}

/// Every environment-variable read in the workspace's code.
fn env_reads(index: &Index, read: &impl Fn(&Path) -> Option<String>) -> Result<Vec<NamedRead>> {
    let mut reads = Vec::new();
    let parsers = Parsers::new();

    for (path, info) in index.files() {
        let accessors = accessors_for(info.language);
        if accessors.is_empty() && !reads::follows(info.language) {
            continue;
        }
        let Some(source) = read(path) else {
            continue;
        };
        let line_index = LineIndex::new(&source);
        let mut parsed = None;
        let mut found = Vec::new();

        if reads::follows(info.language) {
            if let Ok(tree) = parsers.parse(info.language, &source) {
                found = reads::named(info.language, &source, &tree);
            }
        }
        for accessor in accessors {
            for (offset, _) in source.match_indices(accessor.prefix) {
                let rest = &source[offset + accessor.prefix.len()..];
                let Some(name) = variable_name_after(rest, accessor.skip_arguments) else {
                    continue;
                };
                let tree = parsed.get_or_insert_with(|| parsers.parse(info.language, &source).ok());
                if tree.as_ref().is_some_and(|tree| in_a_comment(tree, offset)) {
                    continue;
                }
                found.push((offset, name));
            }
        }
        for (offset, name) in found {
            let line = line_index.line_col(offset, &source).line;
            let text = line_index
                .line_span(line)
                .map(|s| s.text(&source).trim().to_string())
                .unwrap_or_default();
            reads.push(NamedRead {
                name,
                read: EnvRead {
                    file: path.clone(),
                    line,
                    language: info.language,
                    text,
                    // The link is a string match, never a resolved reference.
                    confidence: Confidence::NameOnly,
                },
            });
        }
    }
    Ok(reads)
}

fn in_a_comment(tree: &crate::parse::Parsed, offset: usize) -> bool {
    let mut node = tree.node_at(offset);
    while let Some(current) = node {
        if current.kind().contains("comment") {
            return true;
        }
        node = current.parent();
    }
    false
}

/// One way a language names an environment variable.
struct Accessor {
    /// The text that introduces the read.
    prefix: &'static str,
    /// Arguments standing between the prefix and the name.
    skip_arguments: usize,
}

const fn first(prefix: &'static str) -> Accessor {
    Accessor {
        prefix,
        skip_arguments: 0,
    }
}

const fn past(prefix: &'static str, skip_arguments: usize) -> Accessor {
    Accessor {
        prefix,
        skip_arguments,
    }
}

const ZIG: &[Accessor] = &[
    past("std.process.getEnvVarOwned(", 1),
    past("std.process.hasEnvVar(", 1),
    first("std.process.hasEnvVarConstant("),
    first("std.posix.getenv("),
    first("std.c.getenv("),
];
const BASH: &[Accessor] = &[first("${"), first("$")];

/// The accessors that introduce an environment variable name.
fn accessors_for(language: Language) -> &'static [Accessor] {
    match language {
        Language::Zig => ZIG,
        Language::Bash => BASH,
        Language::Python
        | Language::Go
        | Language::Rust
        | Language::Java
        | Language::TypeScript
        | Language::Tsx
        | Language::Html
        | Language::Css
        | Language::Scss
        | Language::Sass
        | Language::Hcl
        | Language::Yaml
        | Language::Helm
        | Language::Xml
        | Language::Json
        | Language::Lean
        | Language::Markdown => &[],
    }
}

/// Does any program written in this language read the environment in a way stitch sees?
pub fn reads_environment(language: Language) -> bool {
    reads::follows(language) || !accessors_for(language).is_empty()
}

/// Read the variable name following an accessor, past any arguments before it.
fn variable_name_after(rest: &str, skip_arguments: usize) -> Option<String> {
    let mut rest = rest;
    for _ in 0..skip_arguments {
        // This follows a flat argument list and no other.
        let comma = rest.find(',')?;
        if rest[..comma].contains(['(', ')', '{', '}']) {
            return None;
        }
        rest = &rest[comma + 1..];
    }
    let trimmed = rest.trim_start();
    let quoted = trimmed.starts_with('"') || trimmed.starts_with('\'');
    let body = if quoted { &trimmed[1..] } else { trimmed };

    let end = body.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    let name = &body[..end];

    // Environment variables are conventionally upper case; requiring that keeps a
    // bare `$path` in a shell script from being mistaken for one.
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        || !name.chars().any(|c| c.is_ascii_uppercase())
    {
        return None;
    }
    Some(name.to_string())
}

/// Render chains for display.
pub fn format_chains(chains: &[Chain]) -> String {
    let mut out = String::new();
    for chain in chains {
        out.push_str(&format!("{}\n", chain.env_var));
        if let (Some(path), Some(file)) = (&chain.values_path, &chain.values_file) {
            out.push_str(&format!(
                "  from  .Values.{}  ({})\n",
                path.join("."),
                file.display()
            ));
        } else if let Some(path) = &chain.values_path {
            out.push_str(&format!(
                "  from  .Values.{}  (no values file defines it)\n",
                path.join(".")
            ));
        }
        out.push_str(&format!(
            "  set   {}:{}\n",
            chain.declared_in.display(),
            chain.declared_line
        ));
        if let Some(condition) = &chain.conditional_on {
            out.push_str(&format!("  only  when `{condition}` renders\n"));
        }
        if chain.reads.is_empty() {
            out.push_str("  read  nothing in this workspace reads it\n");
        }
        for read in &chain.reads {
            out.push_str(&format!(
                "  read  {}:{}  [{}]  {}\n",
                read.file.display(),
                read.line,
                read.confidence.as_str(),
                read.text
            ));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::testing::workspace;

    const CHART: &str = "name: demo\nversion: 0.1.0\n";
    const VALUES: &str = "db:\n  url: postgres://localhost\nreplicas: 2\n";
    const DEPLOYMENT: &str = "spec:\n  containers:\n    - name: app\n      env:\n        - name: DATABASE_URL\n          value: {{ .Values.db.url }}\n";

    #[test]
    fn links_a_values_key_through_an_env_var_into_python() {
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
            (
                "app/main.py",
                "import os\n\ndef connect():\n    return os.environ[\"DATABASE_URL\"]\n",
            ),
        ]);

        let chains = chains(&index).unwrap();
        let chain = chains
            .iter()
            .find(|c| c.env_var == "DATABASE_URL")
            .unwrap_or_else(|| {
                panic!(
                    "no chain: {:?}",
                    chains.iter().map(|c| &c.env_var).collect::<Vec<_>>()
                )
            });

        assert_eq!(
            chain.values_path.as_deref(),
            Some(&["db".to_string(), "url".to_string()][..])
        );
        assert!(chain.values_file.is_some(), "values.yaml should be located");
        assert_eq!(chain.reads.len(), 1, "got {:?}", chain.reads);
        assert_eq!(chain.reads[0].language, Language::Python);
    }

    #[test]
    fn the_code_link_is_never_claimed_as_certain() {
        // A program names its variable with a string; nothing can prove it is the
        // one a manifest declares.
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
            (
                "app/main.py",
                "import os\nx = os.getenv(\"DATABASE_URL\")\n",
            ),
        ]);
        let chains = chains(&index).unwrap();
        let chain = chains.iter().find(|c| c.env_var == "DATABASE_URL").unwrap();
        assert!(chain
            .reads
            .iter()
            .all(|r| r.confidence == Confidence::NameOnly));
    }

    #[test]
    fn finds_reads_in_every_supported_language() {
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
            ("a/main.py", "import os\nos.environ[\"DATABASE_URL\"]\n"),
            ("a/main.go", "package main\n\nimport \"os\"\n\nfunc main() { _ = os.Getenv(\"DATABASE_URL\") }\n"),
            ("a/main.rs", "fn main() { let _ = std::env::var(\"DATABASE_URL\"); }\n"),
            ("a/app.ts", "export const u = process.env.DATABASE_URL;\n"),
        ]);
        let chains = chains(&index).unwrap();
        let chain = chains.iter().find(|c| c.env_var == "DATABASE_URL").unwrap();

        let langs = chain.languages();
        for expected in [
            Language::Python,
            Language::Go,
            Language::Rust,
            Language::TypeScript,
        ] {
            assert!(langs.contains(&expected), "missing {expected}: {langs:?}");
        }
    }

    #[test]
    fn a_variable_nothing_reads_is_reported_as_orphaned() {
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
            ("app/main.py", "print('unrelated')\n"),
        ]);
        let chains = chains(&index).unwrap();
        let chain = chains.iter().find(|c| c.env_var == "DATABASE_URL").unwrap();
        assert!(chain.is_orphaned());
    }

    #[test]
    fn a_container_name_is_not_mistaken_for_an_env_var() {
        // `- name: app` names a container, not a variable; only `name` keys under an
        // `env:` list count.
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
        ]);
        let chains = chains(&index).unwrap();
        assert!(
            !chains.iter().any(|c| c.env_var == "app"),
            "got {:?}",
            chains.iter().map(|c| &c.env_var).collect::<Vec<_>>()
        );
    }

    #[test]
    fn lower_case_names_are_not_treated_as_environment_variables() {
        assert_eq!(
            variable_name_after("\"DATABASE_URL\")", 0),
            Some("DATABASE_URL".into())
        );
        assert_eq!(variable_name_after("\"lower_case\")", 0), None);
        assert_eq!(variable_name_after("path/to/thing", 0), None);
        assert_eq!(variable_name_after("\"MIXED_case\")", 0), None);
    }

    #[test]
    fn a_name_behind_an_allocator_is_still_read() {
        // Zig passes the allocator first, so the name is the second argument.
        assert_eq!(
            variable_name_after("allocator, \"DATABASE_URL\")", 1),
            Some("DATABASE_URL".into())
        );
        assert_eq!(
            variable_name_after(" gpa.allocator(), \"PORT\")", 1),
            None,
            "this does not follow an argument that is itself a call"
        );
        assert_eq!(variable_name_after("allocator)", 1), None);
    }

    #[test]
    fn a_literal_env_value_still_produces_a_chain() {
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            (
                "chart/templates/d.yaml",
                "spec:\n  env:\n    - name: LOG_LEVEL\n      value: debug\n",
            ),
            ("app/main.py", "import os\nos.getenv(\"LOG_LEVEL\")\n"),
        ]);
        let chains = chains(&index).unwrap();
        let chain = chains.iter().find(|c| c.env_var == "LOG_LEVEL").unwrap();
        // No template action, so no .Values path, but the chain into code holds.
        assert!(chain.values_path.is_none());
        assert_eq!(chain.reads.len(), 1);
    }

    const COMPOSE: &str = "services:\n  app:\n    image: probe/app\n    environment:\n      - APP_MODE=compose\n      - DB_URL=postgres://compose-db/app\n      - ORPHAN_VAR=nobody-reads-me\n";
    const K8S: &str = "apiVersion: apps/v1\nkind: Deployment\nspec:\n  template:\n    spec:\n      containers:\n        - name: app\n          env:\n            - name: APP_MODE\n              value: k8s\n            - name: K8S_ONLY_ORPHAN\n              value: also-unread\n";
    const SETTINGS: &str =
        "import os\n\nAPP_MODE = os.environ[\"APP_MODE\"]\nDB_URL = os.getenv(\"DB_URL\", \"sqlite:///dev.db\")\n";

    #[test]
    fn a_compose_environment_list_entry_is_a_set_source() {
        let (_tmp, index) = workspace(&[
            ("deploy/docker-compose.yml", COMPOSE),
            ("app/settings.py", SETTINGS),
        ]);
        let chains = chains(&index).unwrap();
        let db = chains
            .iter()
            .find(|c| c.env_var == "DB_URL")
            .unwrap_or_else(|| {
                panic!(
                    "no DB_URL chain: {:?}",
                    chains.iter().map(|c| &c.env_var).collect::<Vec<_>>()
                )
            });
        assert!(db.declared_in.ends_with("docker-compose.yml"));
        assert_eq!(db.reads.len(), 1, "got {:?}", db.reads);
        assert_eq!(db.reads[0].language, Language::Python);
    }

    #[test]
    fn a_compose_environment_map_entry_is_a_set_source() {
        let (_tmp, index) = workspace(&[
            (
                "deploy/docker-compose.yml",
                "services:\n  app:\n    environment:\n      APP_MODE: from-map\n",
            ),
            ("app/settings.py", SETTINGS),
        ]);
        let chains = chains(&index).unwrap();
        let chain = chains.iter().find(|c| c.env_var == "APP_MODE").unwrap();
        assert!(chain.declared_in.ends_with("docker-compose.yml"));
        assert_eq!(chain.reads.len(), 1);
    }

    #[test]
    fn a_variable_set_by_compose_and_kubernetes_lists_both_sources() {
        let (_tmp, index) = workspace(&[
            ("deploy/docker-compose.yml", COMPOSE),
            ("k8s/deploy.yaml", K8S),
            ("app/settings.py", SETTINGS),
        ]);
        let chains = chains(&index).unwrap();
        let app_mode: Vec<_> = chains.iter().filter(|c| c.env_var == "APP_MODE").collect();
        assert_eq!(app_mode.len(), 2, "got {app_mode:?}");
        assert!(app_mode
            .iter()
            .any(|c| c.declared_in.ends_with("docker-compose.yml")));
        assert!(app_mode
            .iter()
            .any(|c| c.declared_in.ends_with("deploy.yaml")));
        for chain in &app_mode {
            assert_eq!(chain.reads.len(), 1, "each source joins the read");
        }
    }

    #[test]
    fn compose_variables_nothing_reads_join_orphan_detection() {
        let (_tmp, index) = workspace(&[
            ("deploy/docker-compose.yml", COMPOSE),
            ("k8s/deploy.yaml", K8S),
            ("app/settings.py", SETTINGS),
        ]);
        let orphans: Vec<String> = chains(&index)
            .unwrap()
            .into_iter()
            .filter(Chain::is_orphaned)
            .map(|c| c.env_var)
            .collect();
        assert!(orphans.contains(&"ORPHAN_VAR".to_string()), "{orphans:?}");
        assert!(
            orphans.contains(&"K8S_ONLY_ORPHAN".to_string()),
            "{orphans:?}"
        );
        assert!(!orphans.contains(&"APP_MODE".to_string()), "{orphans:?}");
    }

    #[test]
    fn an_environment_key_outside_a_services_file_sets_nothing() {
        // The compose shape is `services:` at the top level.
        let (_tmp, index) = workspace(&[
            (
                "conf/settings.yaml",
                "config:\n  environment:\n    - APP_MODE=x\n",
            ),
            ("app/settings.py", SETTINGS),
        ]);
        let chains = chains(&index).unwrap();
        assert!(
            !chains.iter().any(|c| c.env_var == "APP_MODE"),
            "got {:?}",
            chains.iter().map(|c| &c.env_var).collect::<Vec<_>>()
        );
    }

    #[test]
    fn format_is_readable_and_names_the_uncertainty() {
        let (_tmp, index) = workspace(&[
            ("chart/Chart.yaml", CHART),
            ("chart/values.yaml", VALUES),
            ("chart/templates/deployment.yaml", DEPLOYMENT),
            ("app/main.py", "import os\nos.environ[\"DATABASE_URL\"]\n"),
        ]);
        let text = format_chains(&chains(&index).unwrap());
        assert!(text.contains("DATABASE_URL"), "got:\n{text}");
        assert!(text.contains(".Values.db.url"), "got:\n{text}");
        assert!(text.contains("name-only"), "got:\n{text}");
    }
}
