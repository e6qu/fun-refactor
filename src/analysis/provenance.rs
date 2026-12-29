//! Config-language value provenance: where a configured value comes from, and what consumes it.

use crate::helm;
use crate::index::Index;
use crate::lang::{Language, LanguageClass};
use crate::model::{Confidence, Reference, ReferenceKind, Symbol, SymbolId, SymbolKind};
use crate::parse::Parsers;
use crate::span::{LineIndex, Span};
use anyhow::{anyhow, bail, Result};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

/// Which way the provenance walk runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Where does this value come from?
    Backward,
    /// What consumes this value?
    Forward,
}

/// What kind of provenance edge one hop crossed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// The declaration the query started from.
    Declaration,
    /// One value spliced into another: `var.x`, `local.y`, `${...}`.
    Substitution,
    /// A source that competes with others under a precedence order.
    Override,
    /// A declared default, used only when nothing overrides it.
    Default,
    /// A YAML alias expanding its anchor.
    Expansion,
    /// An output read from another Terraform module.
    ModuleOutput,
    /// A `{{ ...
    TemplateAction,
    /// A `define`d template body, or a site that `include`s one.
    NamedTemplate,
    /// A CSS `var()` reference.
    VarFunction,
    /// A use site (forward direction).
    Use,
}

impl EdgeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EdgeKind::Declaration => "declaration",
            EdgeKind::Substitution => "substitution",
            EdgeKind::Override => "override",
            EdgeKind::Default => "default",
            EdgeKind::Expansion => "expansion",
            EdgeKind::ModuleOutput => "module-output",
            EdgeKind::TemplateAction => "template-action",
            EdgeKind::NamedTemplate => "named-template",
            EdgeKind::VarFunction => "var()",
            EdgeKind::Use => "use",
        }
    }
}

/// Why a provenance chain stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    /// A literal, or anything else that is its own source.
    Origin(String),
    /// Something outside the code sets the value: tfvars, `-var`, `TF_VAR_*`, `--set`, `-f`.
    ExternalInput {
        name: String,
        required: bool,
        sources: String,
    },
    /// A reference that names nothing findable in the workspace.
    Unresolved(String),
    /// The walk hit the depth limit; more may lie beyond.
    DepthLimit,
    /// A `{{ ... }}` action decides the value.
    RenderDependent(String),
    /// Something renders only when a template conditional holds.
    Conditional { what: String, condition: String },
    /// A provider computes this at apply time; no configuration holds it.
    ComputedAtApply(String),
    /// Several sources compete and the workspace does not show which wins.
    PrecedenceUndetermined(String),
    /// A competition the caller's [`ValuesInputs`] decided.
    DecidedGivenInputs {
        subject: String,
        /// The source that supplies the value, as written.
        decided_by: String,
        unsupplied: Vec<String>,
    },
    /// The symbol holds no value at all (a resource block, a chart heading…).
    NotAValue(String),
}

impl std::fmt::Display for StopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StopReason::Origin(what) => write!(f, "origin: {what}"),
            StopReason::ExternalInput {
                name,
                required,
                sources,
            } => {
                if *required {
                    write!(
                        f,
                        "'{name}' is an external input with no value in the workspace; it comes from {sources}"
                    )
                } else {
                    write!(f, "'{name}' can still be overridden externally, from {sources}")
                }
            }
            StopReason::Unresolved(what) => write!(f, "'{what}' resolves to nothing in the workspace"),
            StopReason::DepthLimit => write!(f, "depth limit reached; more may lie beyond"),
            StopReason::RenderDependent(what) => write!(
                f,
                "render-dependent: a template action settles {what}, and a mask covers it before parsing; the render decides it"
            ),
            StopReason::Conditional { what, condition } => write!(
                f,
                "conditional: {what} renders only under `{condition}`, which the values are not known well enough to decide here"
            ),
            StopReason::ComputedAtApply(what) => write!(
                f,
                "the provider computes '{what}' at apply time; no configuration holds this value"
            ),
            StopReason::PrecedenceUndetermined(what) => {
                write!(f, "precedence undetermined: {what}")
            }
            StopReason::DecidedGivenInputs {
                subject,
                decided_by,
                unsupplied,
            } => {
                if unsupplied.is_empty() {
                    write!(
                        f,
                        "{decided_by} settles {subject}, as the strongest input the caller gave"
                    )
                } else {
                    write!(
                        f,
                        "{decided_by} settles {subject} given the inputs the caller gave; {} outside that list would change it",
                        unsupplied.join(" and ")
                    )
                }
            }
            StopReason::NotAValue(what) => write!(f, "{what} declares no value to trace"),
        }
    }
}

/// One hop in a provenance chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hop {
    pub symbol: Option<SymbolId>,
    pub kind: EdgeKind,
    /// The expression as written at this hop.
    pub text: String,
    pub file: PathBuf,
    pub span: Span,
    /// 1-based line of `span` in `file`.
    pub line: usize,
    pub depth: usize,
    pub confidence: Confidence,
}

/// CSS specificity as the spec's (a, b, c) triple: ids, class-likes, elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity {
    pub ids: u32,
    pub classes: u32,
    pub elements: u32,
}

impl std::fmt::Display for Specificity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({},{},{})", self.ids, self.classes, self.elements)
    }
}

/// Where a source sits in its language's override order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Precedence {
    pub rank: u32,
    /// Human-readable level, e.g.
    pub label: String,
    /// Set for CSS, where the cascade compares specificity before source order.
    pub specificity: Option<Specificity>,
    /// Set for CSS `!important`, which reverses origin order.
    pub important: bool,
    /// The `@layer` a CSS declaration belongs to, if any.
    pub layer: Option<String>,
}

impl Precedence {
    fn level(rank: u32, label: impl Into<String>) -> Self {
        Self {
            rank,
            label: label.into(),
            specificity: None,
            important: false,
            layer: None,
        }
    }
}

/// One of several sources competing to supply the same value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetingSource {
    pub hop: Hop,
    pub precedence: Precedence,
    /// True for the source that supplies the value, as far as the workspace shows.
    pub wins: bool,
    /// Why this source won or lost.
    pub reason: String,
}

/// Every source competing to supply one value, with the winner marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Competition {
    /// What is being competed for, e.g.
    pub subject: String,
    /// The precedence model applied, stated in full.
    pub model: String,
    /// False when the workspace does not show which of *these* sources wins.
    pub decided: bool,
    /// Sorted strongest first.
    pub sources: Vec<CompetingSource>,
}

impl Competition {
    pub fn winner(&self) -> Option<&CompetingSource> {
        self.sources.iter().find(|s| s.wins)
    }

    pub fn losers(&self) -> Vec<&CompetingSource> {
        self.sources.iter().filter(|s| !s.wins).collect()
    }
}

/// The result of a provenance query.
#[derive(Debug, Clone)]
pub struct Provenance {
    pub direction: Direction,
    pub root: SymbolId,
    /// The hop chain, in visit order.
    pub hops: Vec<Hop>,
    pub competitions: Vec<Competition>,
    /// Every boundary the walk refused to cross, so gaps stay visible.
    pub stops: Vec<(usize, StopReason)>,
}

impl Provenance {
    pub fn is_empty(&self) -> bool {
        self.hops.is_empty()
    }

    /// Does any stop match `predicate`?
    pub fn stopped_because(&self, predicate: impl Fn(&StopReason) -> bool) -> bool {
        self.stops.iter().any(|(_, r)| predicate(r))
    }

    pub fn format_tree(&self) -> String {
        self.format_tree_under(Path::new(""))
    }

    /// [`Self::format_tree`], with each path under `root` spelled relative to it.
    pub fn format_tree_under(&self, root: &Path) -> String {
        let mut out = String::new();
        for hop in &self.hops {
            let confidence = if hop.confidence.is_safe_to_rewrite() {
                String::new()
            } else {
                format!(" [{}]", hop.confidence.as_str())
            };
            out.push_str(&format!(
                "{}{} {}  ({}:{}){}\n",
                "  ".repeat(hop.depth),
                hop.kind.as_str(),
                hop.text,
                hop.file.strip_prefix(root).unwrap_or(&hop.file).display(),
                hop.line,
                confidence
            ));
        }
        for competition in &self.competitions {
            out.push_str(&format!(
                "\n{}: {}{}\n",
                competition.subject,
                competition.model,
                if competition.decided {
                    ""
                } else {
                    " (not decidable from the workspace alone)"
                }
            ));
            for source in &competition.sources {
                out.push_str(&format!(
                    "  {} {} [{}]  ({}:{}): {}\n",
                    if source.wins { "WINS " } else { "loses" },
                    source.hop.text,
                    source.precedence.label,
                    source
                        .hop
                        .file
                        .strip_prefix(root)
                        .unwrap_or(&source.hop.file)
                        .display(),
                    source.hop.line,
                    source.reason
                ));
            }
        }
        if !self.stops.is_empty() {
            out.push_str("\nStopped at:\n");
            for (depth, reason) in &self.stops {
                out.push_str(&format!("{}- {reason}\n", "  ".repeat(*depth)));
            }
        }
        out
    }
}

/// Whether provenance analysis applies to this file's language.
pub fn applies_to(index: &Index, file: &Path) -> bool {
    index
        .file(file)
        .is_some_and(|info| info.language.class() == LanguageClass::Config)
}

/// What only the caller knows: the values inputs of a `helm` invocation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValuesInputs {
    /// `-f`/`--values` files in command-line order.
    pub files: Vec<PathBuf>,
    /// `--set` and `--set-string` assignments, which outrank every `-f` file.
    pub sets: Vec<helm::SetValue>,
}

/// The `file` a hop carries when its source is the command line and not a file.
pub const COMMAND_LINE: &str = "<command line>";

/// The `--set` family as a flag parser collects it, one list per flag.
#[derive(Debug, Default, Clone, Copy)]
pub struct SetFlags<'a> {
    /// `--set key=value`
    pub sets: &'a [String],
    /// `--set-string key=value`
    pub strings: &'a [String],
    /// `--set-file key=path`
    pub files: &'a [String],
    /// `--set-json key=json`
    pub jsons: &'a [String],
}

impl<'a> SetFlags<'a> {
    /// Only `--set`, which is what most callers pass.
    pub fn of(sets: &'a [String]) -> Self {
        Self {
            sets,
            ..Self::default()
        }
    }
}

impl ValuesInputs {
    /// Parse the raw flag strings a CLI collects.
    pub fn parse(files: &[PathBuf], flags: SetFlags<'_>) -> Result<Self> {
        let mut parsed: Vec<helm::SetValue> = Vec::new();
        let mut from: Vec<&'static str> = Vec::new();
        let take = |values: Vec<helm::SetValue>, parsed: &mut Vec<_>, from: &mut Vec<_>| {
            for value in values {
                from.push(value.flag());
                parsed.push(value);
            }
        };
        for argument in flags.sets {
            take(helm::parse_set(argument, false)?, &mut parsed, &mut from);
        }
        for argument in flags.strings {
            take(helm::parse_set(argument, true)?, &mut parsed, &mut from);
        }
        for argument in flags.files {
            take(helm::parse_set_file(argument)?, &mut parsed, &mut from);
        }
        for argument in flags.jsons {
            take(helm::parse_set_json(argument)?, &mut parsed, &mut from);
        }
        for (i, set) in parsed.iter().enumerate() {
            for (j, other) in parsed.iter().enumerate().take(i) {
                if from[i] == from[j] || set.path != other.path {
                    continue;
                }
                bail!(
                    "`{} {}` and `{} {}` both set {}, and the flags do not record which came \
                     first; write both under the same flag",
                    from[j],
                    other.text,
                    from[i],
                    set.text,
                    set.keys().join(".")
                );
            }
        }
        Ok(Self {
            files: files.to_vec(),
            sets: parsed,
        })
    }

    /// The caller supplied nothing: every answer is the workspace-only one.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.sets.is_empty()
    }

    /// The channels the caller said nothing about, spelled as a command line spells them.
    pub fn unsupplied(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.files.is_empty() {
            out.push("a `-f` values file".to_string());
        }
        if self.sets.is_empty() {
            out.push("a `--set`".to_string());
        }
        out
    }

    /// The inputs as a command line, for messages.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = self
            .files
            .iter()
            .map(|f| format!("-f {}", f.display()))
            .collect();
        parts.extend(self.sets.iter().map(|s| s.to_string()));
        parts.join(" ")
    }

    /// Resolve every `-f` path to the file the index holds, refusing anything it cannot read.
    pub fn resolve(&self, index: &Index) -> Result<Self> {
        let mut files = Vec::new();
        for given in &self.files {
            files.push(resolve_values_file(index, given)?);
        }
        Ok(Self {
            files,
            sets: self.sets.clone(),
        })
    }

    /// The `-f` position of a file, counting from 1, if it is one of them.
    fn file_position(&self, path: &Path) -> Option<usize> {
        self.files.iter().position(|f| f == path).map(|i| i + 1)
    }
}

/// Find the indexed file a `-f` argument names.
fn resolve_values_file(index: &Index, given: &Path) -> Result<PathBuf> {
    let canonical = given.canonicalize().ok();
    if let Some(path) = canonical.as_ref().filter(|p| index.file(p).is_some()) {
        return Ok(path.clone());
    }
    let matches: Vec<PathBuf> = index
        .files()
        .map(|(path, _)| path.clone())
        .filter(|path| Some(path) == canonical.as_ref() || path.ends_with(given))
        .collect();
    match matches.len() {
        1 => Ok(matches[0].clone()),
        0 => bail!(
            "`-f {}` is not in the scanned workspace, so nothing can rank its keys against \
             the chart's; scan the directory holding it, or drop the flag",
            given.display()
        ),
        _ => bail!(
            "`-f {}` matches {} scanned files ({}); give a path that names one",
            given.display(),
            matches.len(),
            matches
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Trace backwards: where does this configured value come from?
pub fn provenance(index: &Index, symbol: SymbolId, max_depth: usize) -> Result<Provenance> {
    provenance_with_inputs(index, symbol, max_depth, &ValuesInputs::default())
}

/// Trace backwards, told what the `helm` command line supplies.
pub fn provenance_with_inputs(
    index: &Index,
    symbol: SymbolId,
    max_depth: usize,
    inputs: &ValuesInputs,
) -> Result<Provenance> {
    let sym = index
        .symbol(symbol)
        .ok_or_else(|| anyhow!("no symbol with id {symbol:?} in this index"))?;
    crate::capabilities::record(crate::capabilities::Capability::Provenance, sym.language);
    refuse_unless_it_substitutes(sym)?;

    let mut ctx = Ctx::new(
        index,
        max_depth,
        Direction::Backward,
        symbol,
        inputs.resolve(index)?,
    );
    match sym.language {
        Language::Hcl => ctx.hcl_backward(sym, EdgeKind::Declaration, 0)?,
        // A keyed document, whichever syntax wrote it.
        Language::Yaml | Language::Helm | Language::Json => {
            ctx.keyed_backward(sym, EdgeKind::Declaration, 0)?
        }
        Language::Css | Language::Scss | Language::Sass => ctx.css_backward(sym, 0)?,
        other => {
            unreachable!("refuse_unless_it_substitutes rejects {other} before the dispatch runs")
        }
    }
    Ok(ctx.out)
}

/// Trace forwards: what consumes this configured value?
pub fn consumers(index: &Index, symbol: SymbolId, max_depth: usize) -> Result<Provenance> {
    consumers_with_inputs(index, symbol, max_depth, &ValuesInputs::default())
}

/// Trace forwards, told what the `helm` command line supplies.
pub fn consumers_with_inputs(
    index: &Index,
    symbol: SymbolId,
    max_depth: usize,
    inputs: &ValuesInputs,
) -> Result<Provenance> {
    let sym = index
        .symbol(symbol)
        .ok_or_else(|| anyhow!("no symbol with id {symbol:?} in this index"))?;
    crate::capabilities::record(crate::capabilities::Capability::Provenance, sym.language);
    refuse_unless_it_substitutes(sym)?;

    let mut ctx = Ctx::new(
        index,
        max_depth,
        Direction::Forward,
        symbol,
        inputs.resolve(index)?,
    );
    match sym.language {
        Language::Hcl => ctx.hcl_forward(sym, EdgeKind::Declaration, 0, &[])?,
        Language::Yaml | Language::Helm => ctx.yaml_forward(sym, 0)?,
        Language::Css | Language::Scss | Language::Sass => ctx.css_forward(sym, 0)?,
        other => {
            unreachable!("refuse_unless_it_substitutes rejects {other} before the dispatch runs")
        }
    }
    Ok(ctx.out)
}

/// Whether this language has a value-substitution model to trace.
pub fn supports_provenance(language: Language) -> bool {
    matches!(
        language,
        Language::Hcl
            | Language::Yaml
            | Language::Helm
            // A JSON document is a tree of keys and a key path is an address, the same as a
            // values file's.
            | Language::Json
            | Language::Css
            | Language::Scss
            | Language::Sass
    )
}

/// Refuse an imperative language outright, pointing at the analysis that does apply
/// to it.
fn refuse_unless_it_substitutes(sym: &Symbol) -> Result<()> {
    if sym.language.class() == LanguageClass::Imperative {
        // The message names `fr flow`, a command the reader can run.
        bail!(
            "{} is imperative: '{}' has a dataflow, not a substitution/override \
             provenance; `fr flow` traces it instead",
            sym.language,
            sym.name
        );
    }
    if !supports_provenance(sym.language) {
        // The two dispatches have arms for five languages.
        return Err(crate::refactor::Refusal::Unsupported {
            operation: "tracing provenance".into(),
            language: sym.language,
            because: "this language has no value-substitution model to trace: a value lands where the code uses it",
        }
        .into());
    }
    Ok(())
}

struct Ctx<'a> {
    index: &'a Index,
    max_depth: usize,
    out: Provenance,
    /// Symbols already expanded, so cyclic configuration terminates.
    seen: HashSet<SymbolId>,
    entered: Vec<Instance>,
    seen_within: HashSet<(SymbolId, Vec<Instance>)>,
    /// Named Helm templates already followed, so a `define` that includes itself
    /// (directly or through another) terminates.
    included: HashSet<String>,
    sources: HashMap<PathBuf, String>,
    /// What the caller says the `helm` command line supplies, with every `-f` path
    /// already resolved to a file the index holds.
    inputs: ValuesInputs,
}

impl<'a> Ctx<'a> {
    fn new(
        index: &'a Index,
        max_depth: usize,
        direction: Direction,
        root: SymbolId,
        inputs: ValuesInputs,
    ) -> Self {
        Self {
            index,
            max_depth,
            out: Provenance {
                direction,
                root,
                hops: Vec::new(),
                competitions: Vec::new(),
                stops: Vec::new(),
            },
            seen: HashSet::new(),
            entered: Vec::new(),
            seen_within: HashSet::new(),
            included: HashSet::new(),
            sources: HashMap::new(),
            inputs,
        }
    }

    /// A hop whose source is the command line: it has a value and a precedence,
    /// but no file and no line to point at.
    fn command_line_hop(&self, kind: EdgeKind, text: impl Into<String>, depth: usize) -> Hop {
        Hop {
            symbol: None,
            kind,
            text: text.into(),
            file: PathBuf::from(COMMAND_LINE),
            span: Span::new(0, 0),
            line: 0,
            depth,
            confidence: Confidence::Exact,
        }
    }

    fn stop(&mut self, depth: usize, reason: StopReason) {
        if !self
            .out
            .stops
            .iter()
            .any(|(d, r)| *d == depth && r == &reason)
        {
            self.out.stops.push((depth, reason));
        }
    }

    fn source(&mut self, file: &Path) -> Result<String> {
        if let Some(text) = self.sources.get(file) {
            return Ok(text.clone());
        }
        let text = crate::vfs::read_to_string(file)?;
        self.sources.insert(file.to_path_buf(), text.clone());
        Ok(text)
    }

    /// Build a hop, resolving the line number from the file's text.
    fn hop(
        &mut self,
        symbol: Option<SymbolId>,
        kind: EdgeKind,
        text: impl Into<String>,
        file: &Path,
        span: Span,
        depth: usize,
    ) -> Result<Hop> {
        let source = self.source(file)?;
        let line = LineIndex::new(&source).line_col(span.start, &source).line;
        Ok(Hop {
            symbol,
            kind,
            text: text.into(),
            file: file.to_path_buf(),
            span,
            line,
            depth,
            // Callers that resolved a weaker edge override this with a struct update.
            confidence: Confidence::Exact,
        })
    }

    fn push_hop(&mut self, hop: Hop) {
        self.out.hops.push(hop);
    }

    /// Depth guard shared by every walk.
    fn over_depth(&mut self, depth: usize) -> bool {
        if depth > self.max_depth {
            self.stop(depth, StopReason::DepthLimit);
            return true;
        }
        false
    }

    /// References inside a byte range of one file, in source order.
    fn refs_in(&self, file: &Path, span: Span) -> Vec<&'a Reference> {
        let Some(info) = self.index.file(file) else {
            return Vec::new();
        };
        let mut found: Vec<&Reference> = info
            .references
            .iter()
            .map(|i| &self.index.references[*i])
            .filter(|r| span.contains(r.span))
            .collect();
        found.sort_by_key(|r| r.span.start);
        found
    }
}

/// What a Terraform symbol is, which decides where its value lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HclRole {
    /// `variable "x" {}`, an input, set from outside the module.
    InputVariable,
    /// An attribute of a `locals` block.
    Local,
    /// `output "x" {}`.
    Output,
    /// `module "x" {}`.
    Module,
    /// `resource`/`data` and every other block: not a value.
    Block,
}

/// A `module` block instantiating some module, and the argument it passes for one
/// of that module's input variables.
type Instance = (PathBuf, String);

struct ModuleCall {
    file: PathBuf,
    alias: String,
    /// The value expression passed for the variable, when the call sets it.
    argument: Option<Span>,
}

/// Terraform's reserved evaluation-context namespaces: values the engine supplies.
const HCL_CONTEXT_NAMESPACES: &[&str] = &["each", "count", "self", "path", "terraform"];

/// The block-type keyword decides the role, and extraction records it as the symbol's
/// qualifier.
fn hcl_role(sym: &Symbol, source: &str) -> HclRole {
    let head = sym.full_span.text(source);
    match sym.kind {
        SymbolKind::Module => HclRole::Module,
        SymbolKind::Variable if head.starts_with("variable") => HclRole::InputVariable,
        SymbolKind::Variable => HclRole::Local,
        _ if sym.qualifier.as_deref() == Some("output") => HclRole::Output,
        _ => HclRole::Block,
    }
}

/// The Terraform address a reference spells to reach a symbol.
fn hcl_address(sym: &Symbol, role: HclRole) -> String {
    match role {
        HclRole::InputVariable => format!("var.{}", sym.name),
        HclRole::Local => format!("local.{}", sym.name),
        HclRole::Output => format!("output.{}", sym.name),
        HclRole::Module => format!("module.{}", sym.name),
        HclRole::Block => sym
            .qualifier
            .as_ref()
            .map(|q| format!("{q}.{}", sym.name))
            .unwrap_or_else(|| sym.name.clone()),
    }
}

impl Ctx<'_> {
    fn hcl_backward(&mut self, sym: &Symbol, edge: EdgeKind, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.hcl_first_visit(sym.id) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let role = hcl_role(sym, &source);
        let address = hcl_address(sym, role);
        let value = hcl_value_span(&source, sym, role)?;

        let text = match value {
            Some(span) => format!("{address} = {}", snippet(span.text(&source))),
            None => format!("{address}: {}", snippet(sym.full_span.text(&source))),
        };
        let hop = self.hop(Some(sym.id), edge, text, &sym.file, sym.full_span, depth)?;
        self.push_hop(hop);

        match role {
            HclRole::InputVariable => {
                self.hcl_variable_sources(sym, value, depth)?;
                Ok(())
            }
            HclRole::Local | HclRole::Output => match value {
                Some(span) => self.hcl_follow(&sym.file, &source, span, depth),
                None => {
                    self.stop(
                        depth,
                        StopReason::NotAValue(format!("{address} (no value expression)")),
                    );
                    Ok(())
                }
            },
            HclRole::Module => {
                self.stop(
                    depth,
                    StopReason::NotAValue(format!(
                        "{address} is a module call, not a value; trace one of its outputs"
                    )),
                );
                Ok(())
            }
            HclRole::Block => {
                self.stop(
                    depth,
                    StopReason::NotAValue(format!("{address} is a block, not a value")),
                );
                Ok(())
            }
        }
    }

    fn hcl_first_visit(&mut self, id: SymbolId) -> bool {
        self.seen.insert(id);
        self.seen_within.insert((id, self.entered.clone()))
    }

    /// An input variable's value comes from outside the module.
    fn hcl_variable_sources(
        &mut self,
        sym: &Symbol,
        default: Option<Span>,
        depth: usize,
    ) -> Result<()> {
        let source = self.source(&sym.file)?;
        let mut sources: Vec<(u32, String, PathBuf, Span, String)> = Vec::new();

        if let Some(span) = default {
            sources.push((
                0,
                "default".to_string(),
                sym.file.clone(),
                span,
                format!("default = {}", snippet(span.text(&source))),
            ));
        }

        // A module called by another module takes its inputs from the `module` block's
        // arguments alone.
        let mut callers = self.hcl_module_arguments(sym)?;
        if !callers.is_empty() {
            let entered = self.entered.pop();
            if let Some((file, alias)) = &entered {
                callers.retain(|call| &call.file == file && &call.alias == alias);
            }
            let done = self.hcl_child_module_sources(sym, sources, callers, depth);
            self.entered.extend(entered);
            return done;
        }

        sources.extend(self.hcl_file_sources(&sym.file, &sym.name)?);

        let required = sources.is_empty();
        if !sources.is_empty() {
            // Ties within a rank are broken by file name, matching the alphabetical
            // load order of `*.auto.tfvars`.
            sources.sort_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| file_name(&a.2).cmp(&file_name(&b.2)))
            });
            let winner = sources.len() - 1;
            let mut competing = Vec::new();
            for (i, (rank, label, path, span, text)) in sources.iter().enumerate() {
                // The `default` attribute is a fallback the language declares; the
                // tfvars entries are overrides of it.
                let edge = if *rank == 0 {
                    EdgeKind::Default
                } else {
                    EdgeKind::Override
                };
                let hop = self.hop(None, edge, text.clone(), path, *span, depth + 1)?;
                competing.push(CompetingSource {
                    hop,
                    precedence: Precedence::level(*rank, label.clone()),
                    wins: i == winner,
                    reason: if i == winner {
                        "highest-precedence source visible in the workspace".to_string()
                    } else {
                        format!("overridden by '{}'", sources[winner].1)
                    },
                });
            }
            competing.reverse();
            for source in &competing {
                self.push_hop(source.hop.clone());
            }
            self.out.competitions.push(Competition {
                subject: format!("input variable var.{}", sym.name),
                model: "terraform: default < TF_VAR_* < terraform.tfvars < terraform.tfvars.json < *.auto.tfvars and *.auto.tfvars.json < -var/-var-file"
                    .to_string(),
                // `TF_VAR_*` ranks *between* the sources listed here, so it can
                // change which of them supplies the value, not replace it.
                decided: false,
                sources: competing,
            });
        }

        self.stop(
            depth,
            StopReason::ExternalInput {
                name: format!("var.{}", sym.name),
                required,
                sources:
                    "a *.tfvars file, -var/-var-file on the CLI, or TF_VAR_ in the environment"
                        .to_string(),
            },
        );
        Ok(())
    }

    fn hcl_file_sources(&mut self, beside: &Path, name: &str) -> Result<Vec<FileSource>> {
        let dir = beside.parent().map(Path::to_path_buf);
        let files: Vec<PathBuf> = self
            .index
            .files()
            .map(|(p, _)| p.clone())
            .filter(|p| p.parent().map(Path::to_path_buf) == dir)
            .collect();
        let mut sources = Vec::new();
        for path in files {
            let Some((rank, label)) = tfvars_rank(&file_name(&path)) else {
                continue;
            };
            let text = self.source(&path)?;
            let entry = match file_name(&path).ends_with(".json") {
                true => json_entry(&text, name)?,
                false => tfvars_entry(&text, name)?,
            };
            if let Some((span, value)) = entry {
                let text = format!("{name} = {}", snippet(&value));
                sources.push((rank, label, path.clone(), span, text));
            }
        }
        Ok(sources)
    }

    fn hcl_from_tfvars(&mut self, sym: &Symbol, depth: usize) -> Result<()> {
        let mut sources = self.hcl_file_sources(&sym.file, &sym.name)?;
        sources.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| file_name(&a.2).cmp(&file_name(&b.2)))
        });
        if let Some(winner) = sources.last().filter(|winner| winner.2 != sym.file) {
            self.stop(
                depth,
                StopReason::Origin(format!(
                    "'{}' sets {} after this file, so this entry reaches nothing",
                    winner.1, sym.name
                )),
            );
            return Ok(());
        }
        let dir = sym.file.parent().map(Path::to_path_buf);
        let named: Vec<SymbolId> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.language == Language::Hcl && s.name == sym.name)
            .filter(|s| s.file.parent().map(Path::to_path_buf) == dir && s.file != sym.file)
            .map(|s| s.id)
            .collect();
        let mut declared = None;
        for id in named {
            let candidate = self.index.symbol(id).expect("symbol exists");
            let source = self.source(&candidate.file)?;
            if hcl_role(candidate, &source) == HclRole::InputVariable {
                declared = Some(candidate);
            }
        }
        match declared {
            Some(variable) => self.hcl_forward(variable, EdgeKind::Override, depth + 1, &[]),
            None => {
                self.stop(
                    depth,
                    StopReason::Origin(format!(
                        "no variable \"{}\" block beside {} takes this entry",
                        sym.name,
                        short(&sym.file)
                    )),
                );
                Ok(())
            }
        }
    }

    /// Every `module` block in the workspace that instantiates the module this
    /// variable belongs to, with the argument it passes for that variable.
    fn hcl_module_arguments(&mut self, sym: &Symbol) -> Result<Vec<ModuleCall>> {
        let Some(dir) = sym.file.parent().map(Path::to_path_buf) else {
            return Ok(Vec::new());
        };
        let calls: Vec<(PathBuf, String)> = self
            .index
            .files()
            .filter(|(_, info)| info.language == Language::Hcl)
            .flat_map(|(path, info)| {
                info.imports.iter().filter_map({
                    let path = path.clone();
                    let dir = dir.clone();
                    move |import| {
                        let resolved = path
                            .parent()
                            .map(|d| crate::vfs::normalise(d.join(&import.path)))?;
                        let alias = import.alias.clone()?;
                        (resolved == dir).then(|| (path.clone(), alias))
                    }
                })
            })
            .collect();

        let mut out = Vec::new();
        for (file, alias) in calls {
            let source = self.source(&file)?;
            let block = self
                .index
                .file(&file)
                .into_iter()
                .flat_map(|info| info.symbols.iter())
                .filter_map(|id| self.index.symbol(*id))
                .find(|s| s.kind == SymbolKind::Module && s.name == alias)
                .map(|s| s.full_span);
            let argument = match block {
                Some(span) => {
                    let parsed = Parsers::new().parse(Language::Hcl, &source)?;
                    parsed
                        .root()
                        .descendant_for_byte_range(span.start, span.end)
                        .and_then(|node| block_attribute(node, &source, &sym.name))
                        .map(Span::from)
                }
                None => None,
            };
            out.push(ModuleCall {
                file,
                alias,
                argument,
            });
        }
        Ok(out)
    }

    /// A child module's inputs come from its callers, and from nowhere else.
    fn hcl_child_module_sources(
        &mut self,
        sym: &Symbol,
        mut sources: Vec<(u32, String, PathBuf, Span, String)>,
        callers: Vec<ModuleCall>,
        depth: usize,
    ) -> Result<()> {
        for call in &callers {
            let Some(value) = call.argument else {
                continue;
            };
            let source = self.source(&call.file)?;
            sources.push((
                5,
                format!(
                    "argument of module \"{}\" in {}",
                    call.alias,
                    short(&call.file)
                ),
                call.file.clone(),
                value,
                format!("{} = {}", sym.name, snippet(value.text(&source))),
            ));
        }

        if sources.is_empty() {
            self.stop(
                depth,
                StopReason::ExternalInput {
                    name: format!("var.{}", sym.name),
                    required: true,
                    sources: format!(
                        "the calling module, which passes no '{}' argument",
                        sym.name
                    ),
                },
            );
            return Ok(());
        }

        // Two callers are two instances of the module, each with its own value,
        // not an override of one by the other.
        let per_instance = callers.len() > 1;
        sources.sort_by_key(|s| s.0);
        let winner = sources.len() - 1;

        let mut competing = Vec::new();
        for (i, (rank, label, path, span, text)) in sources.iter().enumerate() {
            let edge = if *rank == 0 {
                EdgeKind::Default
            } else {
                EdgeKind::Substitution
            };
            let hop = self.hop(None, edge, text.clone(), path, *span, depth + 1)?;
            competing.push(CompetingSource {
                hop,
                precedence: Precedence::level(*rank, label.clone()),
                wins: i == winner && !per_instance,
                reason: if per_instance {
                    "one instance of a module called from several places".to_string()
                } else if i == winner {
                    "the calling module sets this input".to_string()
                } else {
                    format!("the default, overridden by the {}", sources[winner].1)
                },
            });
        }
        competing.reverse();
        for source in &competing {
            self.push_hop(source.hop.clone());
        }
        self.out.competitions.push(Competition {
            subject: format!("child module input var.{}", sym.name),
            model:
                "terraform child module: default < the argument its caller passes (tfvars and -var reach the root module only)"
                    .to_string(),
            decided: !per_instance,
            sources: competing,
        });

        if per_instance {
            self.stop(
                depth,
                StopReason::PrecedenceUndetermined(format!(
                    "{} places call this module; each call is a separate instance with its own var.{}",
                    callers.len(),
                    sym.name
                )),
            );
            return Ok(());
        }

        // The winning expression lives in the caller, and keeps going from there.
        let (_, _, file, span, _) = &sources[winner];
        let file = file.clone();
        let span = *span;
        let source = self.source(&file)?;
        self.hcl_follow(&file, &source, span, depth + 1)
    }

    /// Follow every reference inside a Terraform expression to its declaration.
    fn hcl_follow(&mut self, file: &Path, source: &str, value: Span, depth: usize) -> Result<()> {
        let references = self.refs_in(file, value);
        if references.is_empty() {
            self.stop(
                depth,
                StopReason::Origin(format!("literal value {}", snippet(value.text(source)))),
            );
            return Ok(());
        }

        let mut followed = 0usize;
        let mut i = 0;
        while i < references.len() {
            let reference = references[i];
            let namespace = namespace_before(source, reference.span);
            match (reference.kind, namespace.as_deref()) {
                (ReferenceKind::Identifier, Some("var")) => {
                    followed += 1;
                    self.hcl_resolve_and_walk(file, reference, HclRole::InputVariable, depth)?;
                }
                (ReferenceKind::Identifier, Some("local")) => {
                    followed += 1;
                    self.hcl_resolve_and_walk(file, reference, HclRole::Local, depth)?;
                }
                (ReferenceKind::Identifier, Some("module")) => {
                    followed += 1;
                    // The output name is the next segment of the same traversal.
                    let output = references
                        .get(i + 1)
                        .filter(|r| r.kind == ReferenceKind::Field)
                        .map(|r| r.name.clone());
                    self.hcl_module_output(file, reference, output.as_deref(), depth)?;
                    if output.is_some() {
                        i += 1;
                    }
                }
                (ReferenceKind::Identifier, Some(kind)) => {
                    followed += 1;
                    // `aws_s3_bucket.main.arn`, a managed resource attribute.
                    let attribute = references
                        .get(i + 1)
                        .filter(|r| r.kind == ReferenceKind::Field)
                        .map(|r| format!(".{}", r.name))
                        .unwrap_or_default();
                    self.stop(
                        depth + 1,
                        StopReason::ComputedAtApply(format!(
                            "{kind}.{}{attribute}",
                            reference.name
                        )),
                    );
                }
                (ReferenceKind::Field, Some(namespace))
                    if HCL_CONTEXT_NAMESPACES.contains(&namespace) =>
                {
                    followed += 1;
                    self.stop(
                        depth + 1,
                        StopReason::Origin(format!(
                            "Terraform's evaluation context supplies {namespace}.{}",
                            reference.name
                        )),
                    );
                }
                // A trailing attribute or type label, already accounted for by the address it
                // belongs to.
                _ => {}
            }
            i += 1;
        }

        if followed == 0 {
            self.stop(
                depth,
                StopReason::Origin(format!("literal value {}", snippet(value.text(source)))),
            );
        }
        Ok(())
    }

    /// Resolve `var.x` / `local.x` within the module (= the directory) and recurse.
    fn hcl_resolve_and_walk(
        &mut self,
        file: &Path,
        reference: &Reference,
        role: HclRole,
        depth: usize,
    ) -> Result<()> {
        let candidates = self.hcl_candidates(file, &reference.name, role)?;
        match candidates.len() {
            0 => {
                let namespace = if role == HclRole::InputVariable {
                    "var"
                } else {
                    "local"
                };
                self.stop(
                    depth + 1,
                    StopReason::Unresolved(format!("{namespace}.{}", reference.name)),
                );
            }
            1 => {
                let target = self.index.symbol(candidates[0]).expect("candidate exists");
                self.hcl_backward(target, EdgeKind::Substitution, depth + 1)?;
            }
            _ => {
                // Terraform forbids duplicate declarations, so this means the
                // workspace holds more than one module; do not pick one.
                self.stop(
                    depth + 1,
                    StopReason::PrecedenceUndetermined(format!(
                        "{1} declarations spell '{0}' in this module directory",
                        reference.name,
                        candidates.len()
                    )),
                );
            }
        }
        Ok(())
    }

    /// Symbols in the same module directory playing `role`.
    fn hcl_candidates(&mut self, file: &Path, name: &str, role: HclRole) -> Result<Vec<SymbolId>> {
        let dir = file.parent().map(Path::to_path_buf);
        let same_dir: Vec<&Symbol> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.language == Language::Hcl && s.name == name)
            .filter(|s| s.file.parent().map(Path::to_path_buf) == dir)
            .collect();
        let mut out = Vec::new();
        for symbol in same_dir {
            let source = self.source(&symbol.file)?;
            if hcl_role(symbol, &source) == role {
                out.push(symbol.id);
            }
        }
        Ok(out)
    }

    /// `module.m.out`, resolve the module's `source` to a directory and find the
    /// `output "out"` it declares.
    fn hcl_module_output(
        &mut self,
        file: &Path,
        reference: &Reference,
        output: Option<&str>,
        depth: usize,
    ) -> Result<()> {
        let Some(output) = output else {
            self.stop(
                depth + 1,
                StopReason::Unresolved(format!(
                    "this reads module.{} without naming an output",
                    reference.name
                )),
            );
            return Ok(());
        };
        let address = format!("module.{}.{output}", reference.name);

        let Some(info) = self.index.file(file) else {
            self.stop(depth + 1, StopReason::Unresolved(address));
            return Ok(());
        };
        let Some(import) = info
            .imports
            .iter()
            .find(|i| i.alias.as_deref() == Some(reference.name.as_str()))
        else {
            self.stop(
                depth + 1,
                StopReason::Unresolved(format!(
                    "{address} (no module block with a literal source)"
                )),
            );
            return Ok(());
        };

        let Some(dir) = file
            .parent()
            .map(|d| crate::vfs::normalise(d.join(&import.path)))
            .filter(|d| {
                self.index
                    .files()
                    .any(|(p, _)| p.parent() == Some(d.as_path()))
            })
        else {
            self.stop(
                depth + 1,
                StopReason::Unresolved(format!(
                    "{address}: module source '{}' is not in the workspace",
                    import.path
                )),
            );
            return Ok(());
        };

        let mut targets = Vec::new();
        for symbol in self
            .index
            .symbols
            .iter()
            .filter(|s| s.language == Language::Hcl && s.name == output)
            .filter(|s| s.file.parent() == Some(dir.as_path()))
        {
            let source = self.source(&symbol.file)?;
            if hcl_role(symbol, &source) == HclRole::Output {
                targets.push(symbol.id);
            }
        }
        match targets.first() {
            Some(id) => {
                let target = self.index.symbol(*id).expect("output exists");
                self.entered
                    .push((file.to_path_buf(), reference.name.clone()));
                let done = self.hcl_backward(target, EdgeKind::ModuleOutput, depth + 1);
                self.entered.pop();
                done
            }
            None => {
                self.stop(
                    depth + 1,
                    StopReason::Unresolved(format!(
                        "{address}: no output \"{output}\" in {}",
                        crate::vfs::describe_dir(dir)
                    )),
                );
                Ok(())
            }
        }
    }

    /// Forward: which Terraform expressions read this declaration?
    fn hcl_forward(
        &mut self,
        sym: &Symbol,
        edge: EdgeKind,
        depth: usize,
        within: &[String],
    ) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.hcl_first_visit(sym.id) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let role = hcl_role(sym, &source);
        let loaded = tfvars_rank(&file_name(&sym.file)).is_some();
        let address = match loaded {
            true => sym.name.clone(),
            false => hcl_address(sym, role),
        };
        let hop = self.hop(
            Some(sym.id),
            edge,
            format!("{address}: {}", snippet(sym.full_span.text(&source))),
            &sym.file,
            sym.full_span,
            depth,
        )?;
        self.push_hop(hop);
        if loaded {
            return self.hcl_from_tfvars(sym, depth);
        }

        let namespace = match role {
            HclRole::InputVariable => "var",
            HclRole::Local => "local",
            HclRole::Output => {
                let entered = self.entered.pop();
                let done = self.hcl_output_consumers(sym, depth, within, entered.as_ref());
                self.entered.extend(entered);
                return done;
            }
            _ => {
                self.stop(
                    depth,
                    StopReason::NotAValue(format!("{address} is not a substitutable value")),
                );
                return Ok(());
            }
        };

        let fallback = hcl_value_span(&source, sym, role)?.is_some();
        if role == HclRole::InputVariable && fallback && self.entered.is_empty() {
            let callers = self.hcl_module_arguments(sym)?;
            let calls = callers.len();
            let unset = callers.into_iter().filter(|call| call.argument.is_none());
            let unset: Vec<Instance> = unset.map(|call| (call.file, call.alias)).collect();
            if calls > 0 && unset.is_empty() {
                self.stop(
                    depth,
                    StopReason::Origin(format!(
                        "every call of this module passes {}, so this default reaches nothing",
                        sym.name
                    )),
                );
                return Ok(());
            }
            for instance in unset {
                self.entered.push(instance);
                let done = self.hcl_readers(sym, namespace, &address, depth, within);
                self.entered.pop();
                done?;
            }
            if calls > 0 {
                return Ok(());
            }
        }
        self.hcl_readers(sym, namespace, &address, depth, within)
    }

    fn hcl_readers(
        &mut self,
        sym: &Symbol,
        namespace: &str,
        address: &str,
        depth: usize,
        within: &[String],
    ) -> Result<()> {
        let dir = sym.file.parent().map(Path::to_path_buf);
        let uses: Vec<(PathBuf, Span)> = self
            .index
            .references
            .iter()
            .filter(|r| r.language == Language::Hcl && r.name == sym.name)
            .filter(|r| r.file.parent().map(Path::to_path_buf) == dir)
            .map(|r| (r.file.clone(), r.span))
            .collect();

        let mut found = 0;
        for (file, span) in uses {
            let text = self.source(&file)?;
            if namespace_before(&text, span).as_deref() != Some(namespace) {
                continue;
            }
            found += 1;
            let read = attributes_after(&text, span);
            if within.iter().zip(&read).any(|(held, asked)| held != asked) {
                continue;
            }
            let rest = within.get(read.len()..).unwrap_or_default();
            self.hcl_use_site(&file, span, depth + 1, rest)?;
        }
        if found == 0 {
            self.stop(
                depth,
                StopReason::Origin(format!("{address} is read nowhere in this module")),
            );
        }
        Ok(())
    }

    fn hcl_into_module(
        &mut self,
        call: &Symbol,
        span: Span,
        depth: usize,
        rest: &[String],
    ) -> Result<()> {
        let source = self.source(&call.file)?;
        let Some((name, value)) = argument_holding(&source, call.full_span, span)? else {
            return Ok(());
        };
        let imports = self.index.file(&call.file).map(|info| info.imports.iter());
        let Some(dir) = imports
            .into_iter()
            .flatten()
            .find(|import| import.alias.as_deref() == Some(call.name.as_str()))
            .and_then(|import| Some(call.file.parent()?.join(&import.path)))
            .map(crate::vfs::normalise)
        else {
            return Ok(());
        };
        let named: Vec<SymbolId> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.language == Language::Hcl && s.name == name)
            .filter(|s| s.file.parent() == Some(dir.as_path()))
            .map(|s| s.id)
            .collect();
        let mut keys = hcl_keys_around(&source, span, value)?;
        keys.extend(rest.iter().cloned());
        for id in named {
            let variable = self.index.symbol(id).expect("symbol exists");
            let text = self.source(&variable.file)?;
            if hcl_role(variable, &text) != HclRole::InputVariable {
                continue;
            }
            self.entered.push((call.file.clone(), call.name.clone()));
            let done = self.hcl_forward(variable, EdgeKind::Substitution, depth, &keys);
            self.entered.pop();
            done?;
        }
        Ok(())
    }

    /// Record a use site and, when it sits inside another declaration, keep going.
    fn hcl_use_site(
        &mut self,
        file: &Path,
        span: Span,
        depth: usize,
        rest: &[String],
    ) -> Result<()> {
        let text = self.source(file)?;
        let line = LineIndex::new(&text).line_col(span.start, &text).line;
        let line_text = LineIndex::new(&text)
            .line_span(line)
            .map(|s| s.text(&text).trim().to_string())
            .unwrap_or_default();
        let hop = self.hop(None, EdgeKind::Use, line_text, file, span, depth)?;
        self.push_hop(hop);

        // The value flows into the innermost declaration containing the use.
        let container = self
            .index
            .file(file)
            .map(|info| {
                info.symbols
                    .iter()
                    .filter_map(|id| self.index.symbol(*id))
                    .filter(|s| s.full_span.contains(span))
                    .min_by_key(|s| s.full_span.len())
                    .map(|s| s.id)
            })
            .unwrap_or_default();
        if let Some(id) = container {
            let symbol = self.index.symbol(id).expect("container exists");
            let source = self.source(&symbol.file)?;
            let role = hcl_role(symbol, &source);
            if role == HclRole::Module {
                return self.hcl_into_module(symbol, span, depth + 1, rest);
            }
            if matches!(role, HclRole::Local | HclRole::Output) {
                let value = hcl_value_span(&source, symbol, role)?;
                let bounds = value.unwrap_or(symbol.full_span);
                let mut within = hcl_keys_around(&source, span, bounds)?;
                within.extend(rest.iter().cloned());
                self.hcl_forward(symbol, EdgeKind::Substitution, depth + 1, &within)?;
            }
        }
        Ok(())
    }

    /// An output is consumed by the calling module as `module.<alias>.<output>`.
    fn hcl_output_consumers(
        &mut self,
        sym: &Symbol,
        depth: usize,
        within: &[String],
        entered: Option<&Instance>,
    ) -> Result<()> {
        let Some(dir) = sym.file.parent().map(Path::to_path_buf) else {
            return Ok(());
        };
        let callers: Vec<(PathBuf, String)> = self
            .index
            .files()
            .filter(|(_, info)| info.language == Language::Hcl)
            .flat_map(|(path, info)| {
                info.imports.iter().filter_map({
                    let path = path.clone();
                    let dir = dir.clone();
                    move |import| {
                        let resolved = path
                            .parent()
                            .map(|d| crate::vfs::normalise(d.join(&import.path)))?;
                        (resolved == dir)
                            .then(|| (path.clone(), import.alias.clone().unwrap_or_default()))
                    }
                })
            })
            .filter(|caller| entered.is_none_or(|instance| instance == caller))
            .collect();

        if callers.is_empty() {
            self.stop(
                depth,
                StopReason::ExternalInput {
                    name: format!("output.{}", sym.name),
                    required: false,
                    sources: "whoever calls this module; no caller is present in the workspace"
                        .to_string(),
                },
            );
            return Ok(());
        }

        for (caller, alias) in callers {
            let text = self.source(&caller)?;
            let uses: Vec<Span> = self
                .refs_in(&caller, Span::new(0, text.len()))
                .into_iter()
                .filter(|r| r.name == sym.name && r.kind == ReferenceKind::Field)
                .filter(|r| {
                    // `module.<alias>.<name>`, the segment before ours is the alias.
                    instance_before(&text, r.span).as_deref() == Some(alias.as_str())
                })
                .map(|r| r.span)
                .collect();
            if uses.is_empty() {
                self.stop(
                    depth + 1,
                    StopReason::Origin(format!(
                        "module \"{alias}\" in {} reads no output named {}",
                        caller.display(),
                        sym.name
                    )),
                );
            }
            for span in uses {
                let read = attributes_after(&text, span);
                if within.iter().zip(&read).any(|(held, asked)| held != asked) {
                    continue;
                }
                let rest = within.get(read.len()..).unwrap_or_default();
                self.hcl_use_site(&caller, span, depth + 1, rest)?;
            }
        }
        Ok(())
    }
}

/// The expression a Terraform declaration binds, if it binds one.
fn hcl_value_span(source: &str, sym: &Symbol, role: HclRole) -> Result<Option<Span>> {
    let parsed = Parsers::new().parse(Language::Hcl, source)?;
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(sym.full_span.start, sym.full_span.end)
    else {
        return Ok(None);
    };
    let value = match role {
        HclRole::Local => child_of_kind(node, "expression"),
        HclRole::InputVariable => block_attribute(node, source, "default"),
        HclRole::Output => block_attribute(node, source, "value"),
        _ => None,
    };
    Ok(value.map(Span::from))
}

/// The `expression` of a named attribute inside a block body.
fn block_attribute<'t>(block: Node<'t>, source: &str, name: &str) -> Option<Node<'t>> {
    let body = child_of_kind(block, "body")?;
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        if child.kind() != "attribute" {
            continue;
        }
        let key = child_of_kind(child, "identifier")?;
        if Span::from(key).text(source) == name {
            return child_of_kind(child, "expression");
        }
    }
    None
}

type FileSource = (u32, String, PathBuf, Span, String);

fn tfvars_rank(name: &str) -> Option<(u32, String)> {
    let auto = name.ends_with(".auto.tfvars") || name.ends_with(".auto.tfvars.json");
    match name {
        "terraform.tfvars" => Some((2, name.to_string())),
        "terraform.tfvars.json" => Some((3, name.to_string())),
        _ if auto => Some((4, format!("{name} (auto-loaded)"))),
        _ => None,
    }
}

fn json_entry(source: &str, name: &str) -> Result<Option<(Span, String)>> {
    let parsed = Parsers::new().parse(Language::Json, source)?;
    let Some(object) = child_of_kind(parsed.root(), "object") else {
        return Ok(None);
    };
    let mut cursor = object.walk();
    for pair in object.named_children(&mut cursor) {
        let (Some(key), Some(value)) = (
            pair.child_by_field_name("key"),
            pair.child_by_field_name("value"),
        ) else {
            continue;
        };
        if Span::from(key).text(source).trim_matches('"') == name {
            let value = Span::from(value).text(source).to_string();
            return Ok(Some((Span::from(pair), value)));
        }
    }
    Ok(None)
}

fn hcl_keys_around(source: &str, span: Span, within: Span) -> Result<Vec<String>> {
    const PLAIN: [&str; 4] = ["expression", "collection_value", "object", "object_elem"];
    let parsed = Parsers::new().parse(Language::Hcl, source)?;
    let mut keys = Vec::new();
    let mut current = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end);
    while let Some(node) = current {
        let Some(parent) = node
            .parent()
            .filter(|parent| within.contains(Span::from(*parent)))
        else {
            break;
        };
        let key = parent.child_by_field_name("key");
        let value = parent.child_by_field_name("val");
        if parent.kind() == "object_elem" && value.is_some_and(|value| value.id() == node.id()) {
            let key = key.map(|key| Span::from(key).text(source).trim().trim_matches('"'));
            keys.push(key.unwrap_or_default().to_string());
        } else if !PLAIN.contains(&parent.kind()) && parent.kind() != "attribute" {
            keys.clear();
        }
        current = Some(parent);
    }
    keys.reverse();
    Ok(keys)
}

fn instance_before(source: &str, span: Span) -> Option<String> {
    let mut end = span.start.checked_sub(1)?;
    while source[..end].ends_with(']') {
        end = source[..end].rfind('[')?;
    }
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let start = source[..end]
        .rfind(|c: char| !word(c))
        .map_or(0, |at| at + 1);
    let named = source[..start].ends_with("module.") && start < end;
    named.then(|| source[start..end].to_string())
}

fn argument_holding(source: &str, block: Span, span: Span) -> Result<Option<(String, Span)>> {
    let parsed = Parsers::new().parse(Language::Hcl, source)?;
    let node = parsed
        .root()
        .descendant_for_byte_range(block.start, block.end);
    let Some(body) = node.and_then(|node| child_of_kind(node, "body")) else {
        return Ok(None);
    };
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        let key = child_of_kind(child, "identifier");
        let value = child_of_kind(child, "expression").map(Span::from);
        if let (Some(key), Some(value)) = (key, value) {
            if child.kind() == "attribute" && value.contains(span) {
                return Ok(Some((Span::from(key).text(source).to_string(), value)));
            }
        }
    }
    Ok(None)
}

fn attributes_after(source: &str, span: Span) -> Vec<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut rest = &source[span.end.min(source.len())..];
    let mut names = Vec::new();
    while let Some(after) = rest.strip_prefix('.') {
        let end = after.find(|c: char| !word(c)).unwrap_or(after.len());
        if end == 0 || after.starts_with(|c: char| c.is_ascii_digit()) {
            break;
        }
        names.push(after[..end].to_string());
        rest = &after[end..];
    }
    names
}

/// A top-level `name = value` entry of a `.tfvars` file.
fn tfvars_entry(source: &str, name: &str) -> Result<Option<(Span, String)>> {
    let parsed = Parsers::new().parse(Language::Hcl, source)?;
    let Some(body) = child_of_kind(parsed.root(), "body") else {
        return Ok(None);
    };
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        if child.kind() != "attribute" {
            continue;
        }
        let Some(key) = child_of_kind(child, "identifier") else {
            continue;
        };
        if Span::from(key).text(source) != name {
            continue;
        }
        let value = child_of_kind(child, "expression").unwrap_or(child);
        return Ok(Some((
            Span::from(child),
            Span::from(value).text(source).to_string(),
        )));
    }
    Ok(None)
}

/// Rank of a `values-*.yaml` file beside a chart: above every chart values file, because `-f`
/// outranks all of them.
const USER_SUPPLIED: u32 = 100;

/// Rank of the first `--set`.
const SET_SUPPLIED: u32 = 1_000_000;

/// Where a candidate value stands.
#[derive(Clone)]
enum ValuesOrigin {
    /// A key in a values file.
    Key { file: PathBuf, symbol: SymbolId },
    /// An assignment on the command line, which is in no file at all.
    Set(helm::SetValue),
}

/// A candidate source for one Helm values key.
#[derive(Clone)]
struct ValuesSource {
    rank: u32,
    label: String,
    /// The list element the source sets, `ports[0]`, when it sets one.
    element: Option<String>,
    origin: ValuesOrigin,
    /// False for a values file the supplied inputs never pass.
    participates: bool,
}

impl ValuesSource {
    /// The source as a caller would name it: the assignment or the flag they
    /// wrote, or the chart level when the chart's own value stands.
    fn describe(&self) -> String {
        match &self.origin {
            ValuesOrigin::Set(set) if set.deletes => {
                format!("{}, which removes the key", set.describe())
            }
            ValuesOrigin::Set(set) => set.describe(),
            ValuesOrigin::Key { file, .. } if self.rank >= USER_SUPPLIED => {
                format!("`-f {}`", file_name(file))
            }
            ValuesOrigin::Key { .. } => self.label.clone(),
        }
    }

    /// Sorted weakest first: sources that take no part sink below the ones that do,
    /// so the strongest *effective* source is always last.
    fn sort_key(&self) -> (bool, u32, String) {
        let name = match &self.origin {
            ValuesOrigin::Key { file, .. } => file_name(file),
            ValuesOrigin::Set(set) => set.text.clone(),
        };
        (self.participates, self.rank, name)
    }
}

impl Ctx<'_> {
    fn keyed_backward(&mut self, sym: &Symbol, edge: EdgeKind, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.seen.insert(sym.id) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let hop = self.hop(
            Some(sym.id),
            edge,
            snippet(sym.full_span.text(&source)),
            &sym.file,
            sym.full_span,
            depth,
        )?;
        self.push_hop(hop);

        if sym.kind == SymbolKind::Anchor {
            // An anchor is the origin of every alias that names it.
            self.stop(
                depth,
                StopReason::Origin(format!(
                    "anchor &{} holds {}",
                    sym.name,
                    snippet(sym.full_span.text(&source))
                )),
            );
            return Ok(());
        }
        if sym.kind != SymbolKind::Key {
            self.stop(
                depth,
                StopReason::NotAValue(format!("{} '{}'", sym.kind.as_str(), sym.name)),
            );
            return Ok(());
        }

        // 1.
        let mut expanded = false;
        for reference in self.refs_in(&sym.file, sym.full_span) {
            let Some(target) = reference.target.and_then(|t| self.index.symbol(t)) else {
                self.stop(
                    depth + 1,
                    StopReason::Unresolved(format!("*{}", reference.name)),
                );
                continue;
            };
            if target.kind == SymbolKind::Anchor {
                expanded = true;
                let target_id = target.id;
                let anchor = self.index.symbol(target_id).expect("anchor exists");
                self.keyed_backward(anchor, EdgeKind::Expansion, depth + 1)?;
            }
        }

        // 2.
        let rendered = self.helm_template_value(sym, depth)?;

        // 3.
        let competed = self.helm_values_competition(sym, depth)?;

        if !expanded && !rendered && !competed {
            let value = key_value_text(&source, sym);
            self.stop(
                depth,
                StopReason::Origin(match value {
                    Some(text) => format!("literal value {}", snippet(&text)),
                    None => format!("key '{}' with no scalar value of its own", sym.name),
                }),
            );
        }
        Ok(())
    }

    /// What a Helm template says about one key: the actions that supply its value, and the
    /// conditionals that decide whether the key renders at all.
    fn helm_template_value(&mut self, sym: &Symbol, depth: usize) -> Result<bool> {
        if sym.language != Language::Helm {
            return Ok(false);
        }
        let source = self.source(&sym.file)?;
        let parsed = Parsers::new().parse(Language::Helm, &source)?;
        let template = helm::Template::of(&source, &parsed);

        // The masked tree holds the key unconditionally. A `{{- if }}` around it decides
        // whether the rendered manifest holds it.
        for guard in template.conditions_at(sym.name_span.start) {
            self.stop(
                depth,
                StopReason::Conditional {
                    what: format!("key '{}'", sym.name),
                    condition: guard.describe(),
                },
            );
            // The condition is itself an action reading values, so "when does this
            // key exist" gets an answer and not only a name.
            let opener = template.regions[guard.region].open;
            self.helm_action(&sym.file, &template, opener, depth + 1)?;
        }

        let lines = LineIndex::new(&source);
        let line = lines.line_col(sym.name_span.start, &source).line;
        let Some(line_span) = lines.line_span(line) else {
            return Ok(false);
        };
        // A key's value is what follows it on its own line.
        let value_span = Span::new(sym.name_span.end, line_span.end.max(sym.name_span.end));
        let actions: Vec<usize> = template
            .actions_in(value_span)
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        if actions.is_empty() {
            return Ok(false);
        }

        for action in actions {
            self.helm_action(&sym.file, &template, action, depth + 1)?;
        }
        Ok(true)
    }

    /// Record one template action: what decides it, and where the values it names
    /// come from.
    fn helm_action(
        &mut self,
        file: &Path,
        template: &helm::Template,
        index: usize,
        depth: usize,
    ) -> Result<()> {
        let action = &template.actions[index];
        let text = action.text.clone();
        let span = action.span;

        // The link out of a masked action is name-keyed, so it never claims more
        // than a name match.
        let hop = Hop {
            confidence: Confidence::NameOnly,
            ..self.hop(
                None,
                EdgeKind::TemplateAction,
                text.clone(),
                file,
                span,
                depth,
            )?
        };
        self.push_hop(hop);
        self.stop(depth, StopReason::RenderDependent(text.clone()));

        for guard in template.conditions_at(span.start) {
            self.stop(
                depth,
                StopReason::Conditional {
                    what: text.clone(),
                    condition: guard.describe(),
                },
            );
        }
        for problem in &action.problems {
            self.stop(depth, StopReason::Unresolved(format!("{text}: {problem}")));
        }

        let decides = helm_decides(&action.kind);
        for path in template.values_paths_of(index) {
            self.helm_values_key(file, &path, depth + 1, !decides)?;
        }
        for name in helm_held(action) {
            let sets = |at: &usize| {
                matches!(&template.actions[*at].kind,
                    helm::ActionKind::Assignment { variable } if *variable == name)
            };
            if let Some(setter) = (0..index).rev().find(sets) {
                self.helm_action(file, template, setter, depth + 1)?;
            }
        }
        for builtin in action.builtins() {
            self.stop(
                depth + 1,
                StopReason::ExternalInput {
                    name: format!(".{}", builtin.as_str()),
                    required: true,
                    sources: "Helm's built-in objects, supplied at render time".to_string(),
                },
            );
        }
        for name in action.invokes.clone() {
            self.helm_named_template(file, &name, depth + 1)?;
        }
        Ok(())
    }

    /// Follow `include "name"` into the `define "name"` that supplies its text.
    fn helm_named_template(&mut self, from: &Path, name: &str, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.included.insert(name.to_string()) {
            return Ok(());
        }
        let defines = self.helm_defines(from, name)?;
        if defines.is_empty() {
            self.stop(
                depth,
                StopReason::Unresolved(format!(
                    "an include here names template {name:?} and no `define` in the chart declares it"
                )),
            );
            return Ok(());
        }
        for (file, body) in defines {
            let hop = Hop {
                confidence: Confidence::NameOnly,
                ..self.hop(
                    None,
                    EdgeKind::NamedTemplate,
                    format!("define {name:?}"),
                    &file,
                    body,
                    depth,
                )?
            };
            self.push_hop(hop);

            let source = self.source(&file)?;
            let parsed = Parsers::new().parse(Language::Helm, &source)?;
            let template = helm::Template::of(&source, &parsed);
            let inside: Vec<usize> = template
                .actions_in(body)
                .into_iter()
                .map(|(index, _)| index)
                .collect();
            for index in inside {
                self.helm_action(&file, &template, index, depth + 1)?;
            }
        }
        Ok(())
    }

    /// Every `define "name"` in the chart tree holding `from`, with its body span.
    fn helm_defines(&mut self, from: &Path, name: &str) -> Result<Vec<(PathBuf, Span)>> {
        let mut out = Vec::new();
        for file in self.helm_chart_files(from) {
            let source = self.source(&file)?;
            let parsed = Parsers::new().parse(Language::Helm, &source)?;
            let template = helm::Template::of(&source, &parsed);
            for define in template.defines.iter().filter(|d| d.name == name) {
                out.push((file.clone(), define.body));
            }
        }
        Ok(out)
    }

    /// Every Helm file of the outermost chart enclosing `from`, subcharts included.
    fn helm_chart_files(&self, from: &Path) -> Vec<PathBuf> {
        let Some(chart) = chart_root(from) else {
            return Vec::new();
        };
        let root = chart_levels(&chart, &[])
            .pop()
            .map(|(dir, _)| dir)
            .unwrap_or(chart);
        self.index
            .files()
            .filter(|(path, info)| info.language == Language::Helm && path.starts_with(&root))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Every action in the chart that includes one named template.
    fn helm_include_sites(&mut self, from: &Path, name: &str, depth: usize) -> Result<usize> {
        let mut sites = 0;
        for file in self.helm_chart_files(from) {
            let source = self.source(&file)?;
            let parsed = Parsers::new().parse(Language::Helm, &source)?;
            let template = helm::Template::of(&source, &parsed);
            let calls: Vec<(String, Span)> = template
                .invocations_of(name)
                .map(|call| {
                    let action = &template.actions[call.action];
                    (action.text.clone(), action.span)
                })
                .collect();
            for (text, span) in calls {
                sites += 1;
                let hop = Hop {
                    confidence: Confidence::NameOnly,
                    ..self.hop(None, EdgeKind::NamedTemplate, text, &file, span, depth)?
                };
                self.push_hop(hop);
            }
        }
        Ok(sites)
    }

    /// Resolve a dotted `.Values` path against the chart's values files.
    fn helm_values_key(
        &mut self,
        from: &Path,
        path: &[String],
        depth: usize,
        whole: bool,
    ) -> Result<()> {
        let Some(chart) = chart_root(from) else {
            self.stop(
                depth,
                StopReason::Unresolved(format!(
                    ".Values.{} (no Chart.yaml above {})",
                    path.join("."),
                    from.display()
                )),
            );
            return Ok(());
        };
        let values = chart.join("values.yaml");
        let Some(symbol) = self.find_key(&values, path) else {
            // No values file declares it.
            if self.helm_introduced_key(&chart, path, depth)? {
                return Ok(());
            }
            self.stop(
                depth,
                StopReason::ExternalInput {
                    name: format!(".Values.{}", path.join(".")),
                    required: true,
                    sources: if self.inputs.is_empty() {
                        format!(
                            "outside the chart: no such key in {}, so it must come from -f or --set",
                            values.display()
                        )
                    } else {
                        format!(
                            "outside the chart: no such key in {}, and the inputs supplied ({}) set none either",
                            values.display(),
                            self.inputs.describe()
                        )
                    },
                },
            );
            return Ok(());
        };
        let target = self.index.symbol(symbol).expect("key exists");
        self.keyed_backward(target, EdgeKind::Substitution, depth)?;
        if whole {
            self.helm_entries(symbol, depth + 1)?;
        }
        Ok(())
    }

    fn helm_entries(&mut self, map: SymbolId, depth: usize) -> Result<()> {
        let entries: Vec<SymbolId> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Key && s.container == Some(map))
            .map(|s| s.id)
            .collect();
        for entry in entries {
            let key = self.index.symbol(entry).expect("key exists");
            self.keyed_backward(key, EdgeKind::Substitution, depth)?;
            self.helm_entries(entry, depth + 1)?;
        }
        Ok(())
    }

    /// A key no values file in the chart declares, which the supplied inputs nonetheless set.
    fn helm_introduced_key(&mut self, chart: &Path, path: &[String], depth: usize) -> Result<bool> {
        if self.inputs.is_empty() {
            return Ok(false);
        }
        // A template's `.Values` are its own chart's; the command line addresses
        // them from the outermost chart, under each subchart's name.
        let addressed = chart_levels(chart, path)
            .last()
            .map(|(_, level_path)| level_path.clone())
            .unwrap_or_else(|| path.to_vec());
        let candidates = self.helm_input_candidates(&addressed)?;
        if candidates.is_empty() {
            return Ok(false);
        }
        for candidate in &candidates {
            let what = match &candidate.origin {
                ValuesOrigin::Set(set) => set.describe(),
                ValuesOrigin::Key { file, .. } => format!("`-f {}`", file_name(file)),
            };
            self.stop(
                depth,
                StopReason::Origin(format!(
                    "{what} introduces .Values.{}, a key no values file in {} declares",
                    addressed.join("."),
                    short(chart)
                )),
            );
        }
        self.helm_competition(
            format!(
                "values key {} (introduced by the inputs supplied)",
                addressed.join(".")
            ),
            candidates,
            depth,
        )?;
        Ok(true)
    }

    /// A file whose keys are chart values.
    fn is_values_source(&self, path: &Path) -> bool {
        is_values_file(path) || self.inputs.files.iter().any(|f| f == path)
    }

    /// Report every source that supplies this key, in Helm's override order.
    fn helm_values_competition(&mut self, sym: &Symbol, depth: usize) -> Result<bool> {
        if !self.is_values_source(&sym.file) {
            return Ok(false);
        }
        let Some(chart) = chart_root(&sym.file) else {
            return Ok(false);
        };
        let path = self.key_path(sym);

        // Normalise to the chart that owns the key: a `mysql.image.tag`
        // entry in a parent chart addresses the `image.tag` of subchart `mysql`.
        let (owner, local) = self.descend_to_subchart(&chart, &path);
        let levels = chart_levels(&owner, &local);
        // A `-f` file and a `--set` merge into the values of the *outermost* chart.
        let addressed = levels
            .last()
            .map(|(_, level_path)| level_path.clone())
            .unwrap_or_else(|| local.clone());

        let mut candidates = self.helm_chart_candidates(&levels)?;
        candidates.extend(self.helm_input_candidates(&addressed)?);

        // An assignment that names a list element sets that element and no other.
        let mut elements: Vec<String> = candidates
            .iter()
            .filter_map(|c| c.element.clone())
            .collect();
        elements.sort();
        elements.dedup();
        let subject = format!("values key {}", local.join("."));
        if elements.len() < 2 {
            return self.helm_competition(subject, candidates, depth);
        }
        let mut any = false;
        for element in elements {
            let group: Vec<ValuesSource> = candidates
                .iter()
                .filter(|c| c.element.is_none() || c.element.as_deref() == Some(element.as_str()))
                .cloned()
                .collect();
            any |= self.helm_competition(format!("{subject} at {element}"), group, depth)?;
        }
        Ok(any)
    }

    /// The values files of a chart and each chart enclosing it.
    fn helm_chart_candidates(
        &mut self,
        levels: &[(PathBuf, Vec<String>)],
    ) -> Result<Vec<ValuesSource>> {
        let supplied = !self.inputs.is_empty();
        let mut out = Vec::new();
        for (rank, (dir, level_path)) in levels.iter().enumerate() {
            let files: Vec<PathBuf> = self
                .index
                .files()
                .map(|(p, _)| p.clone())
                .filter(|p| p.parent() == Some(dir.as_path()) && is_values_file(p))
                .collect();
            for file in files {
                let Some(symbol) = self.find_key(&file, level_path) else {
                    continue;
                };
                let is_defaults = file_name(&file) == "values.yaml";
                if is_defaults {
                    out.push(ValuesSource {
                        rank: rank as u32,
                        label: if rank == 0 {
                            format!("chart defaults ({})", file_name(dir))
                        } else {
                            format!("parent chart values ({})", file_name(dir))
                        },
                        element: None,
                        origin: ValuesOrigin::Key { file, symbol },
                        participates: true,
                    });
                    continue;
                }
                if self.inputs.file_position(&file).is_some() {
                    // `-f` places it: it competes at its own position, against the
                    // outermost chart's key path.
                    continue;
                }
                out.push(ValuesSource {
                    rank: USER_SUPPLIED,
                    // With no inputs described, nobody supplied this file.
                    label: if supplied {
                        format!("-f {} (not passed)", file_name(&file))
                    } else {
                        format!("would win under -f {}", file_name(&file))
                    },
                    element: None,
                    origin: ValuesOrigin::Key { file, symbol },
                    participates: !supplied,
                });
            }
        }
        Ok(out)
    }

    /// The sources the caller supplied that set this key.
    fn helm_input_candidates(&mut self, addressed: &[String]) -> Result<Vec<ValuesSource>> {
        let mut out = Vec::new();
        let files = self.inputs.files.clone();
        let total = files.len();
        for (i, file) in files.iter().enumerate() {
            let Some(symbol) = self.find_key(file, addressed) else {
                continue;
            };
            out.push(ValuesSource {
                rank: USER_SUPPLIED + 1 + i as u32,
                label: format!(
                    "user-supplied -f {} ({} of {})",
                    file_name(file),
                    i + 1,
                    total
                ),
                element: None,
                origin: ValuesOrigin::Key {
                    file: file.clone(),
                    symbol,
                },
                participates: true,
            });
        }
        for (i, set) in self.inputs.sets.clone().into_iter().enumerate() {
            if set.keys() != addressed {
                continue;
            }
            let element = set.element();
            let label = match &element {
                Some(element) => format!("{} {element} on the command line", set.flag()),
                None => format!("{} on the command line", set.flag()),
            };
            out.push(ValuesSource {
                rank: SET_SUPPLIED + i as u32,
                label,
                element,
                origin: ValuesOrigin::Set(set),
                participates: true,
            });
        }
        Ok(out)
    }

    /// Rank candidate sources against each other, mark the winner and keep every loser.
    fn helm_competition(
        &mut self,
        subject: String,
        mut candidates: Vec<ValuesSource>,
        depth: usize,
    ) -> Result<bool> {
        let supplied = !self.inputs.is_empty();
        let lone = candidates.len() < 2 && !candidates.iter().any(|c| c.rank >= USER_SUPPLIED);
        if lone && !(supplied && candidates.len() == 1) {
            // A single source is not a competition; the key stands as written.
            if supplied {
                self.stop(
                    depth,
                    StopReason::DecidedGivenInputs {
                        subject,
                        decided_by: candidates
                            .first()
                            .map(|c| c.label.clone())
                            .unwrap_or_else(|| "nothing in the chart".to_string()),
                        unsupplied: self.inputs.unsupplied(),
                    },
                );
            } else {
                self.stop(
                    depth,
                    StopReason::ExternalInput {
                        name: subject,
                        required: false,
                        sources: "`-f` files and `--set` on the helm command line".to_string(),
                    },
                );
            }
            return Ok(false);
        }

        candidates.sort_by_key(|c| c.sort_key());
        let effective: Vec<usize> = (0..candidates.len())
            .filter(|i| candidates[*i].participates)
            .collect();
        if effective.is_empty() {
            // Every source setting this key sits in a file the inputs never pass.
            let ignored: Vec<String> = candidates.iter().map(|c| c.describe()).collect();
            self.stop(
                depth,
                StopReason::ExternalInput {
                    name: subject,
                    required: true,
                    sources: format!(
                        "only {} sets it, and the inputs supplied ({}) do not pass it",
                        ignored.join(" and "),
                        self.inputs.describe()
                    ),
                },
            );
            return Ok(false);
        }
        let top_rank = effective
            .iter()
            .map(|i| candidates[*i].rank)
            .max()
            .unwrap_or_default();
        let contested = effective
            .iter()
            .filter(|i| candidates[**i].rank == top_rank)
            .count()
            > 1;
        let winner = if contested {
            None
        } else {
            effective.last().copied()
        };

        // Without inputs, any `values-*.yaml` in the workspace might reach the render.
        let undecided_files: Vec<String> = candidates
            .iter()
            .filter(|c| c.rank == USER_SUPPLIED && c.participates)
            .filter_map(|c| match &c.origin {
                ValuesOrigin::Key { file, .. } => Some(file_name(file)),
                ValuesOrigin::Set(_) => None,
            })
            .collect();
        let decided = if supplied {
            winner.is_some()
        } else {
            !contested && undecided_files.is_empty()
        };

        let winning_label = winner.map(|i| candidates[i].label.clone());
        let winning_description = winner.map(|i| candidates[i].describe());
        let mut sources = Vec::new();
        for (i, candidate) in candidates.iter().enumerate() {
            let wins = winner == Some(i);
            let reason = self.helm_reason(candidate, wins, contested, top_rank, &winning_label);
            let hop = match &candidate.origin {
                ValuesOrigin::Key { file, symbol } => {
                    let text = self.source(file)?;
                    let key = self.index.symbol(*symbol).expect("key exists");
                    let span = key.full_span;
                    let snippet = snippet(span.text(&text));
                    self.hop(
                        Some(*symbol),
                        EdgeKind::Override,
                        snippet,
                        file,
                        span,
                        depth + 1,
                    )?
                }
                ValuesOrigin::Set(set) => {
                    self.command_line_hop(EdgeKind::Override, set.to_string(), depth + 1)
                }
            };
            sources.push(CompetingSource {
                hop,
                precedence: Precedence::level(candidate.rank, candidate.label.clone()),
                wins,
                reason,
            });
        }
        sources.reverse();
        for source in &sources {
            self.push_hop(source.hop.clone());
        }

        // Only the genuinely command-line-dependent cases are undecided, and each
        // says which input would decide it.
        if contested {
            self.stop(
                depth,
                StopReason::PrecedenceUndetermined(format!(
                    "{} sets {subject}; the winner is whichever `-f` comes last on the helm command line",
                    undecided_files.join(" and ")
                )),
            );
        } else if let Some(file) = undecided_files.first() {
            self.stop(
                depth,
                StopReason::PrecedenceUndetermined(format!(
                    "the chart's values set {subject}, and so does {file}, which applies only if the command line passes `-f {file}`"
                )),
            );
        }
        self.out.competitions.push(Competition {
            subject: subject.clone(),
            model: "helm: subchart values.yaml < parent chart values.yaml < user-supplied -f files, in order < --set"
                .to_string(),
            decided,
            sources,
        });
        if supplied {
            self.stop(
                depth,
                StopReason::DecidedGivenInputs {
                    subject,
                    decided_by: winning_description
                        .unwrap_or_else(|| "nothing: no input supplied sets it".to_string()),
                    unsupplied: self.inputs.unsupplied(),
                },
            );
        } else {
            self.stop(
                depth,
                StopReason::ExternalInput {
                    name: subject,
                    required: false,
                    sources: "`-f` files and `--set` on the helm command line".to_string(),
                },
            );
        }
        Ok(true)
    }

    /// Why one source won or lost, in the terms that decided it.
    fn helm_reason(
        &self,
        candidate: &ValuesSource,
        wins: bool,
        contested: bool,
        top_rank: u32,
        winning_label: &Option<String>,
    ) -> String {
        if !candidate.participates {
            return "not among the `-f` files supplied, so it sets nothing in this invocation"
                .to_string();
        }
        if contested && candidate.rank == top_rank {
            return "ties with another source at the same level; -f order decides".to_string();
        }
        if wins {
            return match (&candidate.origin, candidate.rank) {
                (ValuesOrigin::Set(set), _) if set.deletes => format!(
                    "{} outranks every values file, and null removes the key, so nothing \
                     supplies it",
                    set.describe()
                ),
                (ValuesOrigin::Set(set), _) => format!(
                    "{} outranks every values file, so it decides this key",
                    set.describe()
                ),
                (ValuesOrigin::Key { file, .. }, rank) if rank > USER_SUPPLIED => format!(
                    "the last `-f` supplied that sets this key (`-f {}`)",
                    file_name(file)
                ),
                (ValuesOrigin::Key { file, .. }, USER_SUPPLIED) => format!(
                    "highest-precedence source visible in the workspace, and applies only when the command line passes `-f {}`",
                    file_name(file)
                ),
                _ if !self.inputs.is_empty() => {
                    "the inputs supplied set no value for this key, so the chart's own value stands"
                        .to_string()
                }
                _ => "highest-precedence source visible in the workspace".to_string(),
            };
        }
        match winning_label {
            // The conditional label does not name a source, so "overridden by" would read as a
            // sentence about a sentence.
            Some(label) => match label.strip_prefix("would win under ") {
                Some(flag) => format!("overridden when the command line passes {flag}"),
                None => format!("overridden by {label}"),
            },
            None => "no source here supplies the value".to_string(),
        }
    }

    /// The dotted key path of a mapping key, read off the container chain.
    fn key_path(&self, sym: &Symbol) -> Vec<String> {
        let mut path = vec![sym.name.clone()];
        let mut current = sym;
        while let Some(id) = current.container {
            let Some(parent) = self.index.symbol(id) else {
                break;
            };
            path.push(parent.name.clone());
            current = parent;
        }
        path.reverse();
        path
    }

    fn find_key(&self, file: &Path, path: &[String]) -> Option<SymbolId> {
        let info = self.index.file(file)?;
        info.symbols
            .iter()
            .filter_map(|id| self.index.symbol(*id))
            .find(|s| s.kind == SymbolKind::Key && self.key_path(s) == path)
            .map(|s| s.id)
    }

    /// Walk a values path down through subcharts: in a parent chart, the key
    /// `mysql.image.tag` addresses subchart `mysql`'s own `image.tag`.
    fn descend_to_subchart(&self, chart: &Path, path: &[String]) -> (PathBuf, Vec<String>) {
        let mut chart = chart.to_path_buf();
        let mut path = path.to_vec();
        while !path.is_empty() {
            let child = chart.join("charts").join(&path[0]);
            if !has_chart_yaml(&child) {
                break;
            }
            chart = child;
            path.remove(0);
        }
        (chart, path)
    }

    fn alias_hops(&mut self, anchor: SymbolId, depth: usize) -> Result<usize> {
        let uses: Vec<(PathBuf, Span, String)> = self
            .index
            .references_to(anchor)
            .into_iter()
            .map(|r| (r.file.clone(), r.span, format!("*{}", r.name)))
            .collect();
        for (file, span, text) in &uses {
            let hop = self.hop(
                None,
                EdgeKind::Expansion,
                text.clone(),
                file,
                *span,
                depth + 1,
            )?;
            self.push_hop(hop);
        }
        Ok(uses.len())
    }

    /// Forward: which templates read this values key, and what overrides it?
    fn yaml_forward(&mut self, sym: &Symbol, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.seen.insert(sym.id) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let hop = self.hop(
            Some(sym.id),
            EdgeKind::Declaration,
            snippet(sym.full_span.text(&source)),
            &sym.file,
            sym.full_span,
            depth,
        )?;
        self.push_hop(hop);

        // An anchor's consumers are its aliases, which the index resolves.
        if sym.kind == SymbolKind::Anchor {
            if self.alias_hops(sym.id, depth)? == 0 {
                self.stop(
                    depth,
                    StopReason::Origin(format!("anchor &{} has no aliases", sym.name)),
                );
            }
            return Ok(());
        }

        let anchors: Vec<SymbolId> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Anchor && s.file == sym.file)
            .filter(|s| sym.full_span.contains(s.full_span))
            .map(|s| s.id)
            .collect();
        let mut aliases = 0;
        for anchor in anchors {
            aliases += self.alias_hops(anchor, depth)?;
        }

        self.helm_values_competition(sym, depth)?;

        // A key another manifest reads by name has resolved references, and the index holds
        // them.
        let named_readers: Vec<(PathBuf, Span)> = self
            .index
            .references_to(sym.id)
            .into_iter()
            .map(|r| (r.file.clone(), r.span))
            .collect();
        for (file, span) in &named_readers {
            let text = self.source(file)?;
            let index = LineIndex::new(&text);
            let line = index.line_col(span.start, &text).line;
            let line_text = index
                .line_span(line)
                .map(|s| s.text(&text).trim().to_string())
                .unwrap_or_default();
            let hop = self.hop(None, EdgeKind::Use, line_text, file, *span, depth + 1)?;
            self.push_hop(hop);
        }

        // Templates read values through masked actions; the link is textual.
        let (chart, path) = match chart_root(&sym.file) {
            Some(chart) => {
                let path = self.key_path(sym);
                let (owner, local) = self.descend_to_subchart(&chart, &path);
                (owner, local)
            }
            None => {
                if named_readers.is_empty() && aliases == 0 {
                    self.stop(
                        depth,
                        StopReason::Origin(format!(
                            "{} is not part of a chart, and nothing in the workspace \
                             resolves to this key. A consumer naming it in a form this \
                             tool does not model would not appear here.",
                            short(&sym.file)
                        )),
                    );
                }
                return Ok(());
            }
        };
        let dotted = path.join(".");

        let templates: Vec<PathBuf> = self
            .index
            .files()
            .filter(|(p, info)| {
                info.language == Language::Helm && p.starts_with(chart.join("templates"))
            })
            .map(|(p, _)| p.clone())
            .collect();
        let mut readers = 0;
        for file in templates {
            let text = self.source(&file)?;
            let parsed = Parsers::new().parse(Language::Helm, &text)?;
            let template = helm::Template::of(&text, &parsed);
            let mut reading: Vec<usize> = (0..template.actions.len())
                .filter(|index| {
                    let whole = !helm_decides(&template.actions[*index].kind);
                    template.values_paths_of(*index).iter().any(|p| {
                        let above = whole && !p.is_empty() && path.starts_with(p);
                        p.join(".") == dotted || above
                    })
                })
                .collect();
            let mut at = 0;
            while at < reading.len() {
                let from = reading[at];
                at += 1;
                let helm::ActionKind::Assignment { variable } = &template.actions[from].kind else {
                    continue;
                };
                for (later, action) in template.actions.iter().enumerate().skip(from + 1) {
                    let reads = helm_held(action).contains(variable);
                    if reads && !reading.contains(&later) {
                        reading.push(later);
                    }
                }
            }
            for index in reading.clone() {
                if !helm_decides(&template.actions[index].kind) {
                    continue;
                }
                let governed: Vec<Span> = template
                    .regions
                    .iter()
                    .filter(|region| region.open == index || region.branches.contains(&index))
                    .map(|region| region.body)
                    .collect();
                let keys: Vec<Span> = self
                    .index
                    .file(&file)
                    .into_iter()
                    .flat_map(|info| info.symbols.iter())
                    .filter_map(|id| self.index.symbol(*id))
                    .filter(|s| s.kind == SymbolKind::Key)
                    .map(|s| s.name_span)
                    .filter(|span| governed.iter().any(|body| body.contains_offset(span.start)))
                    .collect();
                let lines = LineIndex::new(&text);
                for key in keys {
                    let line = lines.line_col(key.start, &text).line;
                    let shown = lines
                        .line_span(line)
                        .map(|s| s.text(&text).trim().to_string())
                        .unwrap_or_default();
                    let hop = self.hop(None, EdgeKind::Use, shown, &file, key, depth + 2)?;
                    self.push_hop(hop);
                }
            }
            for index in reading {
                readers += 1;
                let action = &template.actions[index];
                let action_text = action.text.clone();
                let span = action.span;
                let hop = Hop {
                    confidence: Confidence::NameOnly,
                    ..self.hop(
                        None,
                        EdgeKind::TemplateAction,
                        action_text.clone(),
                        &file,
                        span,
                        depth + 1,
                    )?
                };
                self.push_hop(hop);
                self.stop(depth + 1, StopReason::RenderDependent(action_text.clone()));

                // A read under a conditional is a read that may not happen.
                for guard in template.conditions_at(span.start) {
                    self.stop(
                        depth + 1,
                        StopReason::Conditional {
                            what: action_text.clone(),
                            condition: guard.describe(),
                        },
                    );
                }

                // A read inside a `define` happens wherever an include pulls that
                // template in, so the consumers are the include sites and not the body.
                let define = template
                    .define_containing(span.start)
                    .map(|define| define.name.clone());
                if let Some(name) = define {
                    let sites = self.helm_include_sites(&file, &name, depth + 2)?;
                    if sites == 0 {
                        self.stop(
                            depth + 2,
                            StopReason::Origin(format!(
                                "template {name:?} reads {dotted}, and nothing in the chart includes that template."
                            )),
                        );
                    }
                }
            }
        }
        if readers == 0 {
            self.stop(
                depth,
                StopReason::Origin(format!(
                    "no template action in {} names .Values.{dotted}",
                    short(&chart)
                )),
            );
        }
        Ok(())
    }
}

fn helm_decides(kind: &helm::ActionKind) -> bool {
    matches!(
        kind,
        helm::ActionKind::If { .. }
            | helm::ActionKind::ElseIf { .. }
            | helm::ActionKind::With { .. }
            | helm::ActionKind::Range { .. }
    )
}

fn helm_held(action: &helm::Action) -> Vec<String> {
    let mut names = Vec::new();
    for reference in &action.refs {
        if let helm::RefRoot::Variable(name) = &reference.root {
            if !name.is_empty() && !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    names
}

/// The scalar text a `key: value` pair binds, when the pair holds one.
fn key_value_text(source: &str, sym: &Symbol) -> Option<String> {
    let full = sym.full_span.text(source);
    let colon = full.find(':')?;
    let value = full[colon + 1..].trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn is_values_file(path: &Path) -> bool {
    let name = file_name(path);
    name.starts_with("values") && (name.ends_with(".yaml") || name.ends_with(".yml"))
}

fn has_chart_yaml(dir: &Path) -> bool {
    crate::vfs::exists(dir.join("Chart.yaml")) || crate::vfs::exists(dir.join("chart.yaml"))
}

/// The chart directory this file belongs to.
fn chart_root(file: &Path) -> Option<PathBuf> {
    crate::lang::chart_root(file).map(Path::to_path_buf)
}

/// A chart and each chart that encloses it, with the key path as addressed at that level.
fn chart_levels(chart: &Path, local: &[String]) -> Vec<(PathBuf, Vec<String>)> {
    let mut levels = vec![(chart.to_path_buf(), local.to_vec())];
    let mut current = chart.to_path_buf();
    let mut path = local.to_vec();
    while let Some(charts_dir) = current.parent() {
        if file_name(charts_dir) != "charts" {
            break;
        }
        let Some(parent) = charts_dir.parent() else {
            break;
        };
        if !has_chart_yaml(parent) {
            break;
        }
        let mut prefixed = vec![file_name(&current)];
        prefixed.extend(path.iter().cloned());
        path = prefixed;
        current = parent.to_path_buf();
        levels.push((current.clone(), path.clone()));
    }
    levels
}

/// One declaration competing in the cascade.
#[derive(Debug, Clone)]
struct CssDeclaration {
    property: String,
    file: PathBuf,
    span: Span,
    value: Span,
    text: String,
    selector: String,
    specificity: Specificity,
    important: bool,
    layer: Option<String>,
    /// `@media`/`@supports`/`@container` preludes the declaration sits inside.
    conditions: Vec<String>,
}

impl Ctx<'_> {
    fn css_backward(&mut self, sym: &Symbol, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let hop = self.hop(
            Some(sym.id),
            EdgeKind::Declaration,
            snippet(sym.full_span.text(&source)),
            &sym.file,
            sym.full_span,
            depth,
        )?;
        self.push_hop(hop);

        match sym.kind {
            SymbolKind::Property => self.css_property(&sym.name, depth, Some(sym.id)),
            SymbolKind::Selector | SymbolKind::ElementId => self.css_selector(sym, depth),
            other => {
                self.stop(
                    depth,
                    StopReason::NotAValue(format!("{} '{}'", other.as_str(), sym.name)),
                );
                Ok(())
            }
        }
    }

    /// Resolve a custom property through the cascade, then follow its `var()` chain.
    fn css_property(&mut self, name: &str, depth: usize, symbol: Option<SymbolId>) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if let Some(id) = symbol {
            if !self.seen.insert(id) {
                return Ok(());
            }
        }
        let declarations = self.css_declarations_of(name)?;
        if declarations.is_empty() {
            self.stop(depth, StopReason::Unresolved(format!("var({name})")));
            return Ok(());
        }

        let winner = self.css_competition(
            format!("custom property {name}"),
            declarations.clone(),
            depth,
        )?;
        let Some(winner) = winner else {
            return Ok(());
        };

        // The winning declaration's own value may itself be a var() chain.
        let declaration = &declarations[winner];
        let references: Vec<String> = self
            .refs_in(&declaration.file, declaration.value)
            .into_iter()
            .filter(|r| r.name.starts_with("--"))
            .map(|r| r.name.clone())
            .collect();
        if references.is_empty() {
            self.stop(
                depth,
                StopReason::Origin(format!("literal value {}", declaration.text)),
            );
            return Ok(());
        }
        for reference in references {
            let hop = {
                let text = format!("var({reference})");
                let file = declaration.file.clone();
                let span = declaration.value;
                self.hop(None, EdgeKind::VarFunction, text, &file, span, depth + 1)?
            };
            self.push_hop(hop);
            self.css_property(&reference, depth + 1, None)?;
        }
        Ok(())
    }

    /// Every declaration that a rule naming this selector makes, grouped by property.
    fn css_selector(&mut self, sym: &Symbol, depth: usize) -> Result<()> {
        let sites = self.index.definition_group(sym.id);
        let mut declarations: Vec<CssDeclaration> = Vec::new();
        for site in sites {
            let Some(symbol) = self.index.symbol(site) else {
                continue;
            };
            let source = self.source(&symbol.file)?;
            declarations.extend(css_rule_declarations(
                &source,
                &symbol.file,
                symbol.name_span,
            )?);
        }
        if declarations.is_empty() {
            self.stop(
                depth,
                StopReason::NotAValue(format!("selector '{}' declares nothing", sym.name)),
            );
            return Ok(());
        }

        let mut properties: Vec<String> = declarations.iter().map(|d| d.property.clone()).collect();
        properties.sort();
        properties.dedup();
        for property in properties {
            let group: Vec<CssDeclaration> = declarations
                .iter()
                .filter(|d| d.property == property)
                .cloned()
                .collect();
            self.css_competition(format!("{property} on '{}'", sym.name), group, depth)?;
        }
        Ok(())
    }

    /// Every declaration of `property` anywhere in the workspace's stylesheets.
    fn css_declarations_of(&mut self, property: &str) -> Result<Vec<CssDeclaration>> {
        let sites: Vec<(PathBuf, Span)> = self
            .index
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Property && s.name == property)
            .map(|s| (s.file.clone(), s.name_span))
            .collect();
        let mut out = Vec::new();
        for (file, span) in sites {
            let source = self.source(&file)?;
            out.extend(css_declaration_at(&source, &file, span)?);
        }
        Ok(out)
    }

    /// Run the cascade over competing declarations, marking the winner and keeping every loser.
    fn css_competition(
        &mut self,
        subject: String,
        declarations: Vec<CssDeclaration>,
        depth: usize,
    ) -> Result<Option<usize>> {
        let (winner, undetermined) = css_winner(&declarations);
        let conditional: Vec<String> = declarations
            .iter()
            .flat_map(|d| d.conditions.clone())
            .collect();

        let mut order: Vec<usize> = (0..declarations.len()).collect();
        order.sort_by(
            |a, b| match css_compare(&declarations[*a], &declarations[*b]) {
                Some(ordering) => ordering.reverse(),
                None => Ordering::Equal,
            },
        );

        let mut sources = Vec::new();
        for index in order {
            let declaration = &declarations[index];
            let hop = self.hop(
                None,
                EdgeKind::Override,
                declaration.text.clone(),
                &declaration.file,
                declaration.span,
                depth + 1,
            )?;
            let wins = winner == Some(index);
            let mut reason = if wins {
                format!(
                    "wins: specificity {}{}",
                    declaration.specificity,
                    if declaration.important {
                        ", !important"
                    } else {
                        ""
                    }
                )
            } else if undetermined.is_some() {
                format!("specificity {}", declaration.specificity)
            } else {
                let best = &declarations[winner.expect("a winner exists")];
                format!(
                    "loses to '{}' {} at {}:{}",
                    best.selector,
                    best.specificity,
                    short(&best.file),
                    best.text
                )
            };
            if !declaration.conditions.is_empty() {
                reason.push_str(&format!(
                    "; applies only when {} matches",
                    declaration.conditions.join(" and ")
                ));
            }
            sources.push(CompetingSource {
                hop,
                precedence: Precedence {
                    rank: u32::from(declaration.important),
                    label: format!("author stylesheet, selector '{}'", declaration.selector),
                    specificity: Some(declaration.specificity),
                    important: declaration.important,
                    layer: declaration.layer.clone(),
                },
                wins,
                reason,
            });
        }
        for source in &sources {
            self.push_hop(source.hop.clone());
        }
        if let Some(reason) = &undetermined {
            self.stop(depth, StopReason::PrecedenceUndetermined(reason.clone()));
        }
        if !conditional.is_empty() {
            self.stop(
                depth,
                StopReason::PrecedenceUndetermined(format!(
                    "a competing declaration is conditional on {}, which the stylesheet alone cannot decide",
                    conditional.join(" and ")
                )),
            );
        }
        self.out.competitions.push(Competition {
            subject,
            model: "css cascade: origin → !important → layer → specificity → source order"
                .to_string(),
            decided: undetermined.is_none() && conditional.is_empty(),
            sources,
        });
        Ok(winner)
    }

    /// Forward: what reads this custom property or selector?
    fn css_forward(&mut self, sym: &Symbol, depth: usize) -> Result<()> {
        if self.over_depth(depth) {
            return Ok(());
        }
        if !self.seen.insert(sym.id) {
            return Ok(());
        }
        let source = self.source(&sym.file)?;
        let hop = self.hop(
            Some(sym.id),
            EdgeKind::Declaration,
            snippet(sym.full_span.text(&source)),
            &sym.file,
            sym.full_span,
            depth,
        )?;
        self.push_hop(hop);

        let group = self.index.definition_group(sym.id);
        let uses: Vec<(PathBuf, Span, String, Confidence)> = self
            .index
            .references
            .iter()
            .filter(|r| group.iter().any(|id| r.target == Some(*id)))
            .map(|r| (r.file.clone(), r.span, r.name.clone(), r.confidence))
            .collect();
        if uses.is_empty() {
            self.stop(
                depth,
                StopReason::Origin(format!("'{}' is read nowhere in the workspace", sym.name)),
            );
            return Ok(());
        }
        for (file, span, name, confidence) in uses {
            let text = self.source(&file)?;
            let lines = LineIndex::new(&text);
            let line = lines.line_col(span.start, &text).line;
            let line_text = lines
                .line_span(line)
                .map(|s| s.text(&text).trim().to_string())
                .unwrap_or(name);
            let kind = if sym.kind == SymbolKind::Property {
                EdgeKind::VarFunction
            } else {
                EdgeKind::Use
            };
            let hop = Hop {
                confidence,
                ..self.hop(None, kind, line_text, &file, span, depth + 1)?
            };
            self.push_hop(hop);

            // A custom property read inside another declaration carries onward.
            if sym.kind == SymbolKind::Property {
                if let Some(declaration) = css_declaration_containing(&text, &file, span)? {
                    if declaration.property.starts_with("--") {
                        let onward: Vec<SymbolId> = self
                            .index
                            .symbols
                            .iter()
                            .filter(|s| {
                                s.kind == SymbolKind::Property && s.name == declaration.property
                            })
                            .map(|s| s.id)
                            .collect();
                        for id in onward {
                            let next = self.index.symbol(id).expect("property exists");
                            self.css_forward(next, depth + 2)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Compare two declarations by the cascade.
fn css_compare(a: &CssDeclaration, b: &CssDeclaration) -> Option<Ordering> {
    if a.important != b.important {
        return Some(a.important.cmp(&b.important));
    }
    // Unlayered author declarations beat layered ones; `!important` reverses it.
    match (&a.layer, &b.layer) {
        (None, None) => {}
        (None, Some(_)) => {
            return Some(if a.important {
                Ordering::Less
            } else {
                Ordering::Greater
            })
        }
        (Some(_), None) => {
            return Some(if a.important {
                Ordering::Greater
            } else {
                Ordering::Less
            })
        }
        (Some(x), Some(y)) if x != y => return None,
        (Some(_), Some(_)) => {}
    }
    if a.specificity != b.specificity {
        return Some(a.specificity.cmp(&b.specificity));
    }
    if a.file == b.file {
        return Some(a.span.start.cmp(&b.span.start));
    }
    None
}

/// The winning declaration, or the reason there is no determinable winner.
fn css_winner(declarations: &[CssDeclaration]) -> (Option<usize>, Option<String>) {
    if declarations.is_empty() {
        return (None, None);
    }
    let mut best = 0usize;
    for candidate in 1..declarations.len() {
        match css_compare(&declarations[candidate], &declarations[best]) {
            Some(Ordering::Greater) => best = candidate,
            Some(_) => {}
            None => {}
        }
    }
    for (index, declaration) in declarations.iter().enumerate() {
        if index == best {
            continue;
        }
        match css_compare(&declarations[best], declaration) {
            Some(Ordering::Greater) => {}
            Some(_) => {
                return (
                    None,
                    Some(format!(
                        "'{}' and '{}' declare {} with the same weight",
                        declarations[best].selector, declaration.selector, declaration.property
                    )),
                )
            }
            None => {
                let reason = match (&declarations[best].layer, &declaration.layer) {
                    (Some(x), Some(y)) if x != y => format!(
                        "'{}' is in @layer {x} and '{}' in @layer {y}; layer order beats specificity and is not visible here",
                        declarations[best].selector, declaration.selector
                    ),
                    _ => format!(
                        "'{}' ({}) and '{}' ({}) live in different stylesheets, so source order depends on load order",
                        declarations[best].selector,
                        short(&declarations[best].file),
                        declaration.selector,
                        short(&declaration.file)
                    ),
                };
                return (None, Some(reason));
            }
        }
    }
    (Some(best), None)
}

/// Every declaration of the rule whose selector contains `selector_span`.
fn css_rule_declarations(
    source: &str,
    file: &Path,
    selector_span: Span,
) -> Result<Vec<CssDeclaration>> {
    let parsed = Parsers::new().parse(css_language(file), source)?;
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(selector_span.start, selector_span.end)
    else {
        return Ok(Vec::new());
    };
    let Some(rule) = ancestor_of_kind(node, "rule_set") else {
        return Ok(Vec::new());
    };
    // The specificity is that of the one selector in the list that names us.
    let selector = ancestor_selector(node, rule);
    let selector_text = selector
        .map(|s| Span::from(s).text(source).to_string())
        .unwrap_or_else(|| selector_list_text(rule, source));
    let (layer, conditions) = css_context(rule, source);

    let Some(block) = child_of_kind(rule, "block") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut cursor = block.walk();
    for child in block.named_children(&mut cursor) {
        if child.kind() != "declaration" {
            continue;
        }
        if let Some(declaration) = css_declaration_from(
            child,
            source,
            file,
            &selector_text,
            layer.clone(),
            conditions.clone(),
        ) {
            out.push(declaration);
        }
    }
    Ok(out)
}

/// The declaration whose property name is at `span`.
fn css_declaration_at(source: &str, file: &Path, span: Span) -> Result<Vec<CssDeclaration>> {
    let parsed = Parsers::new().parse(css_language(file), source)?;
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
    else {
        return Ok(Vec::new());
    };
    let Some(declaration) = ancestor_of_kind(node, "declaration") else {
        return Ok(Vec::new());
    };
    Ok(css_declaration_context(declaration, source, file)
        .into_iter()
        .collect())
}

/// The declaration containing an arbitrary span, e.g.
fn css_declaration_containing(
    source: &str,
    file: &Path,
    span: Span,
) -> Result<Option<CssDeclaration>> {
    let parsed = Parsers::new().parse(css_language(file), source)?;
    let Some(node) = parsed
        .root()
        .descendant_for_byte_range(span.start, span.end)
    else {
        return Ok(None);
    };
    let Some(declaration) = ancestor_of_kind(node, "declaration") else {
        return Ok(None);
    };
    Ok(css_declaration_context(declaration, source, file))
}

fn css_declaration_context(
    declaration: Node<'_>,
    source: &str,
    file: &Path,
) -> Option<CssDeclaration> {
    let rule = ancestor_of_kind(declaration, "rule_set");
    let selector_text = rule
        .map(|r| selector_list_text(r, source))
        .unwrap_or_else(|| "<no rule>".to_string());
    let (layer, conditions) = css_context(rule.unwrap_or(declaration), source);
    css_declaration_from(declaration, source, file, &selector_text, layer, conditions)
}

fn css_declaration_from(
    declaration: Node<'_>,
    source: &str,
    file: &Path,
    selector: &str,
    layer: Option<String>,
    conditions: Vec<String>,
) -> Option<CssDeclaration> {
    let property = child_of_kind(declaration, "property_name")?;
    let mut important = false;
    let mut value: Option<Span> = None;
    let mut cursor = declaration.walk();
    for child in declaration.named_children(&mut cursor) {
        match child.kind() {
            "property_name" => {}
            "important" => important = true,
            _ => {
                let span = Span::from(child);
                value = Some(match value {
                    Some(current) => Span::new(current.start, span.end),
                    None => span,
                });
            }
        }
    }
    Some(CssDeclaration {
        property: Span::from(property).text(source).to_string(),
        file: file.to_path_buf(),
        span: Span::from(declaration),
        value: value.unwrap_or_else(|| Span::from(declaration)),
        text: snippet(Span::from(declaration).text(source)),
        selector: selector.to_string(),
        specificity: specificity(selector),
        important,
        layer,
        conditions,
    })
}

/// The `@layer` a node sits in, plus any conditional at-rules around it.
fn css_context(node: Node<'_>, source: &str) -> (Option<String>, Vec<String>) {
    let mut layer = None;
    let mut conditions = Vec::new();
    let mut current = node.parent();
    while let Some(parent) = current {
        if parent.kind() == "at_rule" || parent.kind() == "media_statement" {
            let text = Span::from(parent).text(source);
            let head = text
                .lines()
                .next()
                .unwrap_or("")
                .trim_end_matches('{')
                .trim();
            if head.starts_with("@layer") {
                layer = Some(head.trim_start_matches("@layer").trim().to_string());
            } else if head.starts_with("@media")
                || head.starts_with("@supports")
                || head.starts_with("@container")
            {
                conditions.push(head.to_string());
            }
        }
        current = parent.parent();
    }
    (layer, conditions)
}

/// The individual selector inside a selector list that contains `node`.
fn ancestor_selector<'t>(node: Node<'t>, rule: Node<'t>) -> Option<Node<'t>> {
    let selectors = child_of_kind(rule, "selectors")?;
    let mut cursor = selectors.walk();
    let found = selectors
        .named_children(&mut cursor)
        .find(|child| Span::from(*child).contains(Span::from(node)));
    found
}

fn selector_list_text(rule: Node<'_>, source: &str) -> String {
    child_of_kind(rule, "selectors")
        .map(|s| Span::from(s).text(source).to_string())
        .unwrap_or_default()
}

fn css_language(file: &Path) -> Language {
    match file.extension().and_then(|e| e.to_str()) {
        Some("scss") => Language::Scss,
        Some("sass") => Language::Sass,
        _ => Language::Css,
    }
}

/// CSS specificity: (id, class/attribute/pseudo-class, element/pseudo-element).
pub fn specificity(selector: &str) -> Specificity {
    // A selector list has no single specificity.
    let branches = split_top_level(selector, ',');
    if branches.len() > 1 {
        return branches
            .into_iter()
            .map(|part| specificity(&part))
            .max()
            .unwrap_or_default();
    }

    let mut result = Specificity::default();
    let bytes: Vec<char> = selector.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            '#' => {
                result.ids += 1;
                i += 1 + ident_len(&bytes[i + 1..]);
            }
            '.' => {
                result.classes += 1;
                i += 1 + ident_len(&bytes[i + 1..]);
            }
            '[' => {
                result.classes += 1;
                i += bytes[i..]
                    .iter()
                    .position(|c| *c == ']')
                    .map(|p| p + 1)
                    .unwrap_or(bytes.len() - i);
            }
            ':' => {
                let double = bytes.get(i + 1) == Some(&':');
                let start = i + 1 + usize::from(double);
                let len = ident_len(&bytes[start..]);
                let name: String = bytes[start..start + len].iter().collect();
                i = start + len;
                let argument = if bytes.get(i) == Some(&'(') {
                    let (text, consumed) = balanced(&bytes[i..]);
                    i += consumed;
                    Some(text)
                } else {
                    None
                };
                let lowered = name.to_ascii_lowercase();
                if double
                    || matches!(
                        lowered.as_str(),
                        "before" | "after" | "first-line" | "first-letter"
                    )
                {
                    result.elements += 1;
                } else if lowered == "where" {
                    // Contributes nothing, by design.
                } else if matches!(lowered.as_str(), "is" | "not" | "has" | "matches" | "any") {
                    if let Some(inner) = argument {
                        let inner = specificity(&inner);
                        result.ids += inner.ids;
                        result.classes += inner.classes;
                        result.elements += inner.elements;
                    }
                } else {
                    result.classes += 1;
                }
            }
            '*' | ' ' | '>' | '+' | '~' | ')' | '(' => i += 1,
            c if is_ident_char(c) => {
                let len = ident_len(&bytes[i..]);
                // `ns|element`: count the element and drop the namespace prefix.
                if bytes.get(i + len) == Some(&'|') && bytes.get(i + len + 1) != Some(&'|') {
                    i += len + 1;
                    continue;
                }
                result.elements += 1;
                i += len;
            }
            _ => i += 1,
        }
    }
    result
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_' || c == '\\'
}

fn ident_len(rest: &[char]) -> usize {
    rest.iter().take_while(|c| is_ident_char(**c)).count()
}

/// The contents of a parenthesised group, and how many chars it spanned.
fn balanced(rest: &[char]) -> (String, usize) {
    let mut depth = 0usize;
    let mut text = String::new();
    for (i, c) in rest.iter().enumerate() {
        match c {
            '(' => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return (text, i + 1);
                }
            }
            _ => {}
        }
        text.push(*c);
    }
    (text, rest.len())
}

fn split_top_level(text: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c == separator && depth == 0 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
}

/// The namespace segment written immediately before a reference: the `var` of
/// `var.region`, the `module` of `module.network.vpc_id`.
fn namespace_before(source: &str, span: Span) -> Option<String> {
    let bytes = source.as_bytes();
    if span.start == 0 || bytes[span.start - 1] != b'.' {
        return None;
    }
    let end = span.start - 1;
    let mut start = end;
    while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
        start -= 1;
    }
    (start < end).then(|| source[start..end].to_string())
}

fn child_of_kind<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    let found = node.named_children(&mut cursor).find(|c| c.kind() == kind);
    found
}

fn ancestor_of_kind<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut current = Some(node);
    while let Some(candidate) = current {
        if candidate.kind() == kind {
            return Some(candidate);
        }
        current = candidate.parent();
    }
    None
}

/// One line of an expression, marked when there is more of it.
fn snippet(text: &str) -> String {
    let trimmed = text.trim();
    let first = trimmed.lines().next().unwrap_or("").trim();
    if trimmed.lines().count() > 1 {
        format!("{first} …")
    } else {
        first.to_string()
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string()
}

/// The last two path components, for readable messages.
fn short(path: &Path) -> String {
    let mut parts: Vec<String> = path
        .components()
        .rev()
        .take(2)
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    parts.reverse();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specificity_follows_the_spec_counting_rules() {
        assert_eq!(
            specificity("*"),
            Specificity {
                ids: 0,
                classes: 0,
                elements: 0
            }
        );
        assert_eq!(
            specificity("li"),
            Specificity {
                ids: 0,
                classes: 0,
                elements: 1
            }
        );
        assert_eq!(
            specificity(".btn"),
            Specificity {
                ids: 0,
                classes: 1,
                elements: 0
            }
        );
        assert_eq!(
            specificity("#main"),
            Specificity {
                ids: 1,
                classes: 0,
                elements: 0
            }
        );
        assert_eq!(
            specificity("#main .btn:hover"),
            Specificity {
                ids: 1,
                classes: 2,
                elements: 0
            }
        );
        assert_eq!(
            specificity("a[href^=\"http\"]"),
            Specificity {
                ids: 0,
                classes: 1,
                elements: 1
            }
        );
        assert_eq!(
            specificity("p::before"),
            Specificity {
                ids: 0,
                classes: 0,
                elements: 2
            }
        );
        // Legacy single-colon pseudo-elements count as elements, not classes.
        assert_eq!(
            specificity("p:before"),
            Specificity {
                ids: 0,
                classes: 0,
                elements: 2
            }
        );
    }

    #[test]
    fn functional_pseudo_classes_take_their_argument() {
        // `:not()`/`:is()` take their most specific argument; `:where()` takes none.
        assert_eq!(
            specificity(".card:not(.hidden)"),
            Specificity {
                ids: 0,
                classes: 2,
                elements: 0
            }
        );
        assert_eq!(
            specificity(":is(#a, .b)"),
            Specificity {
                ids: 1,
                classes: 0,
                elements: 0
            }
        );
        assert_eq!(
            specificity(":where(#a) .b"),
            Specificity {
                ids: 0,
                classes: 1,
                elements: 0
            }
        );
    }

    #[test]
    fn a_selector_list_reports_its_strongest_branch() {
        assert_eq!(
            specificity(".a, #b"),
            Specificity {
                ids: 1,
                classes: 0,
                elements: 0
            }
        );
    }

    #[test]
    fn namespace_prefix_is_not_counted_as_an_element() {
        assert_eq!(
            specificity("svg|circle"),
            Specificity {
                ids: 0,
                classes: 0,
                elements: 1
            }
        );
    }

    #[test]
    fn terraform_namespaces_are_read_off_the_source() {
        let src = "value = var.region";
        let span = Span::new(src.find("region").unwrap(), src.len());
        assert_eq!(namespace_before(src, span).as_deref(), Some("var"));
        // A bare identifier has no namespace.
        let bare = "value = region";
        let span = Span::new(bare.find("region").unwrap(), bare.len());
        assert_eq!(namespace_before(bare, span), None);
    }
}
