//! What a move would change besides where the code lives.

use super::{crate_module, rust_uses, SymbolKind};
use super::{CrateModule, Index, Language, MovePlan, Path, PathBuf, Refusal, Result, Span, Symbol};
use crate::model::Import;
use crate::parse::{Parsed, Parsers};
use crate::refactor::blocks::{every, function_around, named};
use crate::refactor::evaluation::{bound_side, is_place, Evaluation};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(super) struct Code {
    pub(super) path: PathBuf,
    pub(super) language: Language,
    pub(super) source: String,
    pub(super) parsed: Parsed,
}

impl Code {
    pub(super) fn read(path: &Path, language: Language) -> Option<Code> {
        Self::parse(path, language, crate::vfs::read_to_string(path).ok()?)
    }

    pub(super) fn parse(path: &Path, language: Language, source: String) -> Option<Code> {
        let parsed = Parsers::new().parse(language, &source).ok()?;
        Some(Code {
            path: path.to_path_buf(),
            language,
            source,
            parsed,
        })
    }

    pub(super) fn text(&self, node: Node<'_>) -> &str {
        Span::from(node).text(&self.source)
    }

    fn line(&self, at: usize) -> usize {
        self.source[..at].matches('\n').count() + 1
    }

    fn evaluation(&self) -> Evaluation<'_> {
        Evaluation::new(&self.parsed, &self.source, self.language)
    }

    fn node_at(&self, span: Span) -> Option<Node<'_>> {
        self.parsed
            .root()
            .descendant_for_byte_range(span.start, span.end)
    }

    fn loads(&self, span: Span) -> bool {
        let Some(mut node) = self.node_at(span) else {
            return true;
        };
        if function_around(node).is_some() {
            return false;
        }
        while let Some(parent) = node.parent() {
            if parent.kind() == "if_statement"
                && parent
                    .child_by_field_name("condition")
                    .is_some_and(|test| self.text(test).ends_with("TYPE_CHECKING"))
            {
                return false;
            }
            node = parent;
        }
        true
    }
}

fn refuse<T>(sym: &Symbol, destination: &Path, why: String) -> Result<T> {
    Err(Refusal::Declined {
        detail: format!(
            "moving '{}' to {} could change what the program does: {why}",
            sym.name,
            destination.display()
        ),
    }
    .into())
}

pub(super) fn with_decorators(sym: &Symbol, source: &str) -> Span {
    let code = Code::parse(&sym.file, sym.language, source.to_owned());
    let decorated = code.as_ref().and_then(|code| {
        let holder = code.node_at(sym.full_span)?.parent()?;
        (holder.kind() == "decorated_definition").then(|| Span::from(holder))
    });
    decorated.unwrap_or(sym.full_span)
}

fn is_module_language(language: Language) -> bool {
    matches!(
        language,
        Language::Python | Language::TypeScript | Language::Tsx
    )
}

pub(super) fn free_names(
    code: &Code,
    region: Span,
    declared: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for node in every(code.parsed.root()) {
        let span = Span::from(node);
        if !region.contains(span) {
            continue;
        }
        if code.language == Language::Rust && node.kind().contains("string") {
            found.extend(captured_names(code.text(node)));
        }
        let names = crate::refactor::blocks::is_name(node.kind())
            || matches!(node.kind(), "package_identifier" | "command_name");
        if !names || node.named_child_count() > 0 {
            continue;
        }
        let part_of_another = node.parent().is_some_and(|parent| {
            let field = |name| parent.child_by_field_name(name) == Some(node);
            parent.kind() == "attribute" && field("attribute")
                || parent.kind() == "keyword_argument" && field("name")
                || parent.kind().starts_with("scoped_")
                    && field("name")
                    && parent.child_by_field_name("path").is_some()
        });
        if !part_of_another {
            found.insert(code.text(node).to_owned());
        }
    }
    found.difference(declared).cloned().collect()
}

pub(super) fn captured_names(text: &str) -> Vec<String> {
    let plain = text.replace("{{", "");
    plain
        .split('{')
        .skip(1)
        .filter_map(|rest| {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let closes = rest[name.len()..].starts_with(['}', ':']);
            (closes && !name.is_empty()).then_some(name)
        })
        .collect()
}

pub(super) fn declared_within(index: &Index, sym: &Symbol, region: Span) -> BTreeSet<String> {
    index
        .file(&sym.file)
        .into_iter()
        .flat_map(|info| info.symbols.iter())
        .filter_map(|id| index.symbol(*id))
        .filter(|s| s.id != sym.id && region.contains(s.name_span))
        .map(|s| s.name.clone())
        .collect()
}

fn origins(index: &Index, code: &Code) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let Some(info) = index.file(&code.path) else {
        return found;
    };
    let here = |name: &str| format!("{} {name}", code.path.display());
    if code.language == Language::Rust {
        if let Ok(module) = crate_module(&code.path) {
            for used in rust_uses::uses(code, &module) {
                found.insert(used.local.clone(), used.path.clone());
            }
            for symbol in top_level(index, &code.path) {
                found.insert(
                    symbol.name.clone(),
                    format!("{}::{}", module.use_prefix(), symbol.name),
                );
            }
            return found;
        }
    }
    for import in &info.imports {
        if import.re_export || !code.loads(import.span) {
            continue;
        }
        let from = index
            .resolve_import_path(&code.path, &import.path)
            .map_or_else(|| import.path.clone(), |path| path.display().to_string());
        for name in &import.names {
            let part = match import.is_glob {
                true => String::new(),
                false => format!(" {}", name.original),
            };
            found.insert(name.local.clone(), format!("{from}{part}"));
        }
        if import.names.is_empty() {
            let bound = import.alias.clone().or_else(|| {
                crate::refactor::imports::implicit_binding(&import.path, code.language)
            });
            found.extend(bound.map(|bound| (bound, from)));
        }
    }
    for symbol in top_level(index, &code.path) {
        found.insert(symbol.name.clone(), here(&symbol.name));
    }
    found
}

fn top_level<'a>(index: &'a Index, file: &Path) -> impl Iterator<Item = &'a Symbol> {
    index
        .file(file)
        .into_iter()
        .flat_map(|info| info.symbols.iter())
        .filter_map(move |id| index.symbol(*id))
        .filter(|s| {
            s.is_top_level() && !matches!(s.kind, SymbolKind::Parameter | SymbolKind::Field)
        })
}

fn imports_file(index: &Index, from: &Path, import: &Import, target: &Path) -> bool {
    index.resolve_import_path(from, &import.path).as_deref() == Some(target)
}

fn loaded_by(index: &Index, file: &Path) -> Vec<PathBuf> {
    let Some(info) = index.file(file) else {
        return Vec::new();
    };
    let Some(code) = Code::read(file, info.language) else {
        return Vec::new();
    };
    info.imports
        .iter()
        .filter(|import| code.loads(import.span))
        .filter_map(|import| index.resolve_import_path(file, &import.path))
        .collect()
}

fn reaches(index: &Index, start: Vec<PathBuf>, target: &Path) -> bool {
    let mut seen = BTreeSet::new();
    let mut waiting = start;
    while let Some(file) = waiting.pop() {
        if file == target {
            return true;
        }
        if seen.insert(file.clone()) {
            waiting.extend(loaded_by(index, &file));
        }
    }
    false
}

struct Move<'a> {
    index: &'a Index,
    sym: &'a Symbol,
    destination: &'a Path,
    code: &'a Code,
    landing: Option<Code>,
    statement: Node<'a>,
    region: Span,
    names: BTreeSet<String>,
}

pub(super) fn check(
    index: &Index,
    sym: &Symbol,
    destination: &Path,
    plan: &mut MovePlan,
) -> Result<()> {
    let covered = is_module_language(sym.language)
        || matches!(sym.language, Language::Rust | Language::Go | Language::Bash);
    if !covered {
        return Ok(());
    }
    let Some(code) = Code::read(&sym.file, sym.language) else {
        return Ok(());
    };
    let mut cursor = code.parsed.root().walk();
    let statement = code
        .parsed
        .root()
        .named_children(&mut cursor)
        .find(|node| Span::from(*node).contains(sym.name_span));
    let Some(statement) = statement else {
        return Ok(());
    };
    let region = Span::from(statement);
    let language = crate::lang::detect(destination).unwrap_or(sym.language);
    let names = free_names(&code, region, &declared_within(index, sym, region));
    let this = Move {
        index,
        sym,
        destination,
        code: &code,
        landing: Code::read(destination, language),
        statement,
        region,
        names,
    };
    this.one_declaration()?;
    this.stays_the_same_code()?;
    this.keeps_its_names()?;
    match sym.language {
        Language::Rust => this.rust_visibility(),
        Language::Go => this.go_build(),
        Language::Bash => this.shell(plan),
        _ => this.modules(plan),
    }
}

impl Move<'_> {
    fn refuse<T>(&self, why: impl Into<String>) -> Result<T> {
        refuse(self.sym, self.destination, why.into())
    }

    fn one_declaration(&self) -> Result<()> {
        let kind = self.statement.kind();
        let sometimes = matches!(
            kind,
            "if_statement"
                | "try_statement"
                | "with_statement"
                | "for_statement"
                | "while_statement"
                | "match_statement"
                | "case_statement"
                | "list"
                | "pipeline"
        );
        if sometimes {
            return self.refuse("the program may skip the code that declares it");
        }
        let mut cursor = self.statement.walk();
        let default = kind == "export_statement"
            && self
                .statement
                .children(&mut cursor)
                .any(|child| child.kind() == "default");
        if default {
            return self.refuse("it is the default export, which readers import by place");
        }
        let others: Vec<&Symbol> = top_level(self.index, &self.sym.file)
            .filter(|s| s.id != self.sym.id)
            .collect();
        if let Some(twin) = others.iter().find(|s| s.name == self.sym.name) {
            return self.refuse(format!(
                "line {} declares the same name again",
                self.code.line(twin.name_span.start)
            ));
        }
        let beside = others.iter().find(|s| {
            self.region.contains(s.name_span)
                && self
                    .code
                    .node_at(s.name_span)
                    .is_some_and(|node| !self.inside_a_body(node))
        });
        match beside {
            Some(other) => {
                self.refuse(format!("the same statement also declares '{}'", other.name))
            }
            None => Ok(()),
        }
    }

    fn inside_a_body(&self, node: Node<'_>) -> bool {
        function_around(node).is_some_and(|function| {
            function
                .child_by_field_name("name")
                .is_none_or(|name| name.id() != node.id())
        })
    }

    fn stays_the_same_code(&self) -> Result<()> {
        if self.sym.language != Language::Bash {
            let evaluation = self.code.evaluation();
            if evaluation
                .delete(&self.sym.name, self.sym.full_span)
                .is_err()
            {
                return self
                    .refuse("declaring it runs code, and that code would run at another time");
            }
        }
        if self.sym.language == Language::Go && self.sym.name == "init" {
            return self.refuse("Go runs 'init' functions in the order of their files");
        }
        let same_folder = self.sym.file.parent() == self.destination.parent();
        for node in every(self.statement) {
            let text = self.code.text(node);
            let tied = match self.sym.language {
                Language::Python => {
                    node.kind() == "identifier"
                        && matches!(
                            text,
                            "__name__" | "__file__" | "__package__" | "__spec__" | "globals"
                        )
                        || node.kind() == "relative_import" && !same_folder
                }
                Language::TypeScript | Language::Tsx => {
                    node.kind() == "meta_property" && text.starts_with("import")
                        || text == "import.meta"
                        || node.kind() == "identifier" && matches!(text, "__filename" | "__dirname")
                        || node.kind() == "call_expression"
                            && !same_folder
                            && (text.starts_with("import(") || text.starts_with("require("))
                            && text.contains(['.', '/'])
                }
                Language::Rust => {
                    node.kind() == "super"
                        || node.kind() == "macro_invocation"
                            && text.split('!').next().is_some_and(|name| {
                                matches!(
                                    name.trim(),
                                    "module_path"
                                        | "file"
                                        | "include"
                                        | "include_str"
                                        | "include_bytes"
                                )
                            })
                }
                Language::Bash => matches!(text, "BASH_SOURCE" | "LINENO"),
                _ => false,
            };
            if tied {
                return self.refuse(format!(
                    "`{}` on line {} depends on the file it stands in",
                    text.lines().next().unwrap_or_default(),
                    self.code.line(node.start_byte())
                ));
            }
        }
        Ok(())
    }

    fn keeps_its_names(&self) -> Result<()> {
        let Some(landing) = self.landing.as_ref() else {
            return Ok(());
        };
        if self.sym.language == Language::Bash {
            return Ok(());
        }
        let here = origins(self.index, self.code);
        let there = origins(self.index, landing);
        let Some(home) = here.get(&self.sym.name) else {
            return Ok(());
        };
        if there.get(&self.sym.name).is_some_and(|taken| taken != home) {
            return Err(Refusal::NameCollision {
                existing: self.sym.name.clone(),
                file: self.destination.to_path_buf(),
            }
            .into());
        }
        if let Some((alias, _)) = there
            .iter()
            .find(|(name, origin)| *origin == home && **name != self.sym.name)
        {
            return self.refuse(format!("that file already calls it '{alias}'"));
        }
        let hidden = self.names.iter().find(|name| {
            **name != self.sym.name
                && there
                    .get(*name)
                    .is_some_and(|there| here.get(*name) != Some(there))
        });
        match hidden {
            Some(name) if self.sym.language != Language::Go || here.contains_key(name) => self
                .refuse(format!(
                    "it uses '{name}', which means something else in that file"
                )),
            _ => Ok(()),
        }
    }

    fn left_behind(&self) -> Vec<&Symbol> {
        top_level(self.index, &self.sym.file)
            .filter(|s| s.id != self.sym.id && self.names.contains(&s.name))
            .collect()
    }

    fn modules(&self, plan: &mut MovePlan) -> Result<()> {
        self.unchanging_names()?;
        self.nothing_lists_it()?;
        self.ready_when_used()?;
        let python = self.sym.language == Language::Python;
        let mut reached = loaded_by(self.index, self.destination);
        reached.extend(self.needed_files());
        for file in &plan.imports_added {
            let already = loaded_by(self.index, file);
            if already.iter().any(|loaded| loaded == self.destination) {
                continue;
            }
            if python && reaches(self.index, reached.clone(), file) {
                return self.refuse(format!(
                    "{} would import it, and that file already leads back there, which \
                     makes the files import each other",
                    file.display()
                ));
            }
            let Some(running) = self.runs_when_loaded(&already) else {
                continue;
            };
            return self.refuse(format!(
                "{} would now load {}, and loading it runs line {}",
                file.display(),
                running.0.display(),
                running.1
            ));
        }
        let newly =
            |file: &PathBuf| !loaded_by(self.index, file).contains(&self.destination.to_path_buf());
        let landing = self.landing.as_ref();
        if plan.imports_added.iter().any(newly)
            && landing.is_some_and(|code| code.evaluation().runs_on_load())
        {
            plan.warnings.push(format!(
                "loading {} calls functions while it sets its own names, and more files \
                 load it now",
                self.destination.display()
            ));
        }
        let constant = !self.is_a_function();
        if constant && !python && !self.left_behind().is_empty() && self.source_reads_it() {
            return self.refuse("its value needs names from a file that would import it back");
        }
        Ok(())
    }

    fn is_a_function(&self) -> bool {
        let declared = self
            .code
            .node_at(self.sym.name_span)
            .and_then(|n| n.parent());
        declared.is_some_and(|node| {
            crate::refactor::is_function_definition(node.kind())
                || node
                    .child_by_field_name("value")
                    .is_some_and(|value| crate::refactor::is_function_definition(value.kind()))
                || matches!(
                    node.kind(),
                    "interface_declaration" | "type_alias_declaration"
                )
        })
    }

    fn source_reads_it(&self) -> bool {
        self.index
            .references_to(self.sym.id)
            .iter()
            .any(|r| r.file == self.sym.file && !self.region.contains(r.span))
    }

    fn needed_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = match self.left_behind().is_empty() {
            true => Vec::new(),
            false => vec![self.sym.file.clone()],
        };
        let imports = self.index.file(&self.sym.file).map(|info| &info.imports);
        for import in imports.into_iter().flatten() {
            let bound = import.names.iter().any(|n| self.names.contains(&n.local))
                || import
                    .alias
                    .as_ref()
                    .is_some_and(|a| self.names.contains(a))
                || import.names.is_empty()
                    && crate::refactor::imports::implicit_binding(&import.path, self.sym.language)
                        .is_some_and(|name| self.names.contains(&name));
            if bound {
                files.extend(self.index.resolve_import_path(&self.sym.file, &import.path));
            }
        }
        files.retain(|file| file != self.destination);
        files
    }

    fn runs_when_loaded(&self, already: &[PathBuf]) -> Option<(PathBuf, usize)> {
        let mut seen: BTreeSet<PathBuf> = already.iter().cloned().collect();
        seen.insert(self.sym.file.clone());
        let mut waiting = vec![self.destination.to_path_buf()];
        while let Some(file) = waiting.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let Some(info) = self.index.file(&file) else {
                continue;
            };
            let Some(code) = Code::read(&file, info.language) else {
                continue;
            };
            if let Some(at) = code.evaluation().acts_on_load() {
                return Some((file, code.line(at)));
            }
            waiting.extend(loaded_by(self.index, &file));
        }
        None
    }

    fn unchanging_names(&self) -> Result<()> {
        let evaluation = self.code.evaluation();
        let python = self.sym.language == Language::Python;
        if let Some(at) = evaluation
            .changes(&self.sym.name, Some(self.sym.name_span))
            .first()
        {
            return self.refuse(format!(
                "line {} gives it another value, which an importer would not see",
                self.code.line(*at)
            ));
        }
        let mut watched = vec![self.sym.name.clone()];
        for left in self.left_behind() {
            let changes = evaluation.changes(&left.name, Some(left.name_span));
            let matters = changes
                .iter()
                .find(|at| python || self.region.contains(Span::new(**at, **at)));
            if let Some(at) = matters {
                return self.refuse(format!(
                    "it uses '{}', which line {} changes",
                    left.name,
                    self.code.line(*at)
                ));
            }
            watched.push(left.name.clone());
        }
        for (file, info) in self.index.files() {
            let imports = info
                .imports
                .iter()
                .any(|import| imports_file(self.index, file, import, &self.sym.file));
            if !imports {
                continue;
            }
            let Some(other) = Code::read(file, info.language) else {
                continue;
            };
            for bound in every(other.parsed.root())
                .into_iter()
                .filter_map(bound_side)
            {
                let text = other.text(bound);
                let hit = watched.iter().any(|name| {
                    is_place(bound.kind())
                        && text
                            .strip_suffix(name.as_str())
                            .is_some_and(|rest| rest.ends_with('.'))
                });
                if hit {
                    return self.refuse(format!(
                        "line {} of {} replaces `{text}`",
                        other.line(bound.start_byte()),
                        file.display()
                    ));
                }
            }
        }
        Ok(())
    }

    fn nothing_lists_it(&self) -> Result<()> {
        if self.sym.language != Language::Python {
            return Ok(());
        }
        let quoted = [
            format!("'{}'", self.sym.name),
            format!("\"{}\"", self.sym.name),
        ];
        let listed = named(self.code.parsed.root()).into_iter().any(|node| {
            let text = self.code.text(node);
            text.starts_with("__all__") && quoted.iter().any(|name| text.contains(name))
        });
        match listed {
            true => self.refuse("`__all__` lists it in the file it would leave"),
            false => Ok(()),
        }
    }

    /// The destination declares it last, so nothing there may need it sooner.
    fn ready_when_used(&self) -> Result<()> {
        let Some(landing) = self.landing.as_ref() else {
            return Ok(());
        };
        let hoisted = self.sym.language != Language::Python
            && self.code.text(self.statement).contains("function ")
            && self.is_a_function();
        if hoisted {
            return Ok(());
        }
        let is_import = |span: Span| {
            self.index
                .file(self.destination)
                .is_some_and(|info| info.imports.iter().any(|i| i.span.contains(span)))
        };
        let uses: Vec<Span> = self
            .index
            .references_to(self.sym.id)
            .iter()
            .filter(|r| r.file == *self.destination && !is_import(r.span))
            .map(|r| r.span)
            .collect();
        let sooner = uses.iter().find(|span| landing.loads(**span));
        let acts = landing
            .evaluation()
            .acts_on_load()
            .or_else(|| landing.source.find("if __name__"));
        let at = sooner
            .map(|span| span.start)
            .or(acts.filter(|_| !uses.is_empty()));
        match at {
            Some(at) => self.refuse(format!(
                "line {} of that file can need it before its last line declares it",
                landing.line(at)
            )),
            None => Ok(()),
        }
    }

    fn rust_visibility(&self) -> Result<()> {
        let (Ok(from), Ok(to)) = (crate_module(&self.sym.file), crate_module(self.destination))
        else {
            return Ok(());
        };
        let sees = |inner: &CrateModule, outer: &CrateModule| inner.path.starts_with(&outer.path);
        let private = |node: Node<'_>| {
            let mut cursor = node.walk();
            let shown = node
                .children(&mut cursor)
                .any(|child| child.kind() == "visibility_modifier");
            !shown
        };
        let hides_a_field = self.sym.kind == SymbolKind::Struct
            && every(self.statement).into_iter().any(|node| {
                node.kind() == "field_declaration" && private(node)
                    || node.kind() == "ordered_field_declaration_list" && {
                        let shown = named(node)
                            .iter()
                            .filter(|child| child.kind() == "visibility_modifier")
                            .count();
                        shown * 2 < named(node).len()
                    }
            });
        let used_outside = self.index.references_to(self.sym.id).iter().any(|r| {
            r.file != *self.destination
                && !(r.file == self.sym.file && self.region.contains(r.span))
        });
        if hides_a_field && used_outside && !sees(&from, &to) {
            return self.refuse("code that stays behind could not reach its private fields");
        }
        if sees(&to, &from) {
            return Ok(());
        }
        let members: BTreeSet<&str> = every(self.statement)
            .into_iter()
            .filter(|node| node.kind() == "field_identifier")
            .map(|node| self.code.text(node))
            .collect();
        let hidden = self
            .index
            .file(&self.sym.file)
            .into_iter()
            .flat_map(|info| info.symbols.iter())
            .filter_map(|id| self.index.symbol(*id))
            .filter(|s| matches!(s.kind, SymbolKind::Method | SymbolKind::Field))
            .filter(|s| !s.exported && !self.region.contains(s.name_span))
            .filter(|s| members.contains(s.name.as_str()))
            .find(|s| !self.belongs_to_a_trait(s.name_span));
        match hidden {
            Some(member) => self.refuse(format!(
                "it uses '{}', which is private to the file it would leave",
                member.name
            )),
            None => Ok(()),
        }
    }

    fn belongs_to_a_trait(&self, span: Span) -> bool {
        let mut node = self.code.node_at(span);
        while let Some(current) = node {
            match current.kind() {
                "trait_item" | "enum_item" => return true,
                "impl_item" => return current.child_by_field_name("trait").is_some(),
                _ => node = current.parent(),
            }
        }
        false
    }

    fn go_build(&self) -> Result<()> {
        let condition = |path: &Path, source: &str| {
            let stem = super::stem(path);
            let last = stem.rsplit('_').next().unwrap_or_default().to_owned();
            let marked = stem.contains('_') && GO_BUILD_NAMES.contains(&last.as_str());
            let line = source
                .lines()
                .take_while(|line| !line.starts_with("package "))
                .find(|line| line.starts_with("//go:build"))
                .unwrap_or_default()
                .to_owned();
            (marked.then_some(last), line)
        };
        let landing = self.landing.as_ref();
        let here = condition(&self.sym.file, &self.code.source);
        let there = condition(self.destination, landing.map_or("", |code| &code.source));
        if here != there && (there.0.is_some() || landing.is_some()) {
            return self.refuse("Go builds the two files under different conditions");
        }
        if self.sym.file.parent() == self.destination.parent() {
            return Ok(());
        }
        let package = landing.and_then(|code| super::go_package(self.index, &code.path));
        let package =
            package.or_else(|| super::go_package_of_dir(self.index, self.destination.parent()?));
        let taken = self
            .index
            .files()
            .filter(|(path, _)| path.parent() == self.destination.parent())
            .flat_map(|(path, _)| top_level(self.index, path))
            .find(|s| s.name == self.sym.name);
        if let Some(taken) = taken {
            return Err(Refusal::NameCollision {
                existing: taken.name.clone(),
                file: taken.file.clone(),
            }
            .into());
        }
        let outside: Vec<_> = self
            .index
            .references_to(self.sym.id)
            .into_iter()
            .filter(|r| !(r.file == self.sym.file && self.region.contains(r.span)))
            .collect();
        for reference in &outside {
            let hidden = self.index.file(&reference.file).is_some_and(|info| {
                info.symbols
                    .iter()
                    .filter_map(|id| self.index.symbol(*id))
                    .any(|s| Some(&s.name) == package.as_ref() && s.kind != SymbolKind::Module)
            });
            if hidden {
                return self.refuse(format!(
                    "{} uses the name of the new package for something else",
                    reference.file.display()
                ));
            }
        }
        let lowercase = |text: &str| text.starts_with(|c: char| c.is_lowercase() || c == '_');
        let members = self.index.symbols.iter().find(|s| {
            s.file.parent() == self.sym.file.parent()
                && (s.kind == SymbolKind::Method && s.qualifier.as_ref() == Some(&self.sym.name)
                    || !outside.is_empty()
                        && s.kind == SymbolKind::Field
                        && self.sym.file == s.file
                        && self.region.contains(s.name_span)
                        && lowercase(&s.name))
        });
        if let Some(member) = members {
            return self.refuse(format!(
                "'{}' belongs to it, and only one package can use it",
                member.name
            ));
        }
        let from_main = super::go_package(self.index, &self.sym.file).as_deref() == Some("main");
        let needs = top_level(self.index, &self.sym.file)
            .filter(|s| s.kind != SymbolKind::Module && s.id != self.sym.id)
            .find(|s| self.names.contains(&s.name));
        match needs {
            Some(needed) if from_main => self.refuse(format!(
                "it uses '{}' from package main, which no package can import",
                needed.name
            )),
            _ => Ok(()),
        }
    }

    fn shell(&self, plan: &MovePlan) -> Result<()> {
        let Some(landing) = self
            .landing
            .as_ref()
            .filter(|_| !plan.imports_added.is_empty())
        else {
            return Ok(());
        };
        let mut callers = vec![self.code.source.clone()];
        callers.extend(
            plan.imports_added
                .iter()
                .filter_map(|file| crate::vfs::read_to_string(file).ok()),
        );
        let used = |name: &str| callers.iter().any(|text| super::mentions_word(text, name));
        for statement in named(landing.parsed.root()) {
            let line = landing.line(statement.start_byte());
            let text = landing.text(statement);
            let declared = statement
                .child_by_field_name("name")
                .map(|name| landing.text(name));
            let harmless = match statement.kind() {
                "function_definition" => !declared.is_some_and(used),
                "variable_assignment" => {
                    !declared.is_some_and(used) && !text.contains("$(") && !text.contains('`')
                }
                _ => {
                    text.starts_with("set ")
                        && callers
                            .iter()
                            .all(|caller| caller.lines().any(|line| line.trim() == text.trim()))
                }
            };
            if !harmless {
                return self.refuse(format!("the caller would now run line {line} of that file"));
            }
        }
        Ok(())
    }
}

const GO_BUILD_NAMES: &[&str] = &[
    "test", "linux", "darwin", "windows", "freebsd", "netbsd", "openbsd", "android", "ios", "js",
    "wasip1", "plan9", "solaris", "aix", "amd64", "arm64", "arm", "386", "wasm", "riscv64",
];
