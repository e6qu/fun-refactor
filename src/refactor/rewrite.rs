//! Micro-rewrites: the small, local transformations editors offer as code actions.

use super::blocks::{self, named};
use super::{is_function_definition, is_statement_container, Refusal};
use crate::edit::{Edit, EditSet};
use crate::index::Index;
use crate::lang::Language;
use crate::parse::{Parsed, Parsers};
use crate::span::Span;
use anyhow::Result;
use std::path::Path;
use tree_sitter::Node;

/// A transformation that can apply at a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rewrite {
    /// Swap an if/else's branches, negating the condition.
    InvertIf,
    /// Push a negation through `&&`/`||`, flipping the operator.
    DeMorgan,
    /// Turn a whole-body `if` into an early-return guard.
    GuardClause,
    /// Move a nested function to module scope.
    HoistFunction,
}

impl Rewrite {
    pub fn as_str(&self) -> &'static str {
        match self {
            Rewrite::InvertIf => "invert-if",
            Rewrite::DeMorgan => "de-morgan",
            Rewrite::GuardClause => "guard-clause",
            Rewrite::HoistFunction => "hoist-function",
        }
    }

    pub fn describe(&self) -> &'static str {
        match self {
            Rewrite::InvertIf => "swap the branches and negate the condition",
            Rewrite::DeMorgan => "distribute the negation over the operator",
            Rewrite::GuardClause => "return early instead of nesting the body",
            Rewrite::HoistFunction => "move this nested function to module scope",
        }
    }

    pub fn from_name(name: &str) -> Option<Rewrite> {
        match name {
            "invert-if" => Some(Rewrite::InvertIf),
            "de-morgan" => Some(Rewrite::DeMorgan),
            "guard-clause" => Some(Rewrite::GuardClause),
            "hoist-function" => Some(Rewrite::HoistFunction),
            _ => None,
        }
    }

    pub const ALL: &'static [Rewrite] = &[
        Rewrite::InvertIf,
        Rewrite::DeMorgan,
        Rewrite::GuardClause,
        Rewrite::HoistFunction,
    ];
}

/// A rewrite worked out but not applied.
#[derive(Debug)]
pub struct RewritePlan {
    pub rewrite: Rewrite,
    pub edits: EditSet,
    /// The construct before the change, for display.
    pub before: String,
}

/// Which rewrites apply at `offset`.
pub fn available(index: &Index, file: &Path, offset: usize) -> Result<Vec<Rewrite>> {
    let mut found = Vec::new();
    for rewrite in Rewrite::ALL {
        let Ok(plan) = apply(index, file, offset, *rewrite) else {
            continue;
        };
        if crate::edit::plan(&plan.edits, crate::edit::Validation::ReparseStrict).is_ok() {
            found.push(*rewrite);
        }
    }
    Ok(found)
}

/// Apply `rewrite` at `offset`.
pub fn apply(index: &Index, file: &Path, offset: usize, rewrite: Rewrite) -> Result<RewritePlan> {
    if let Some(language) = index.file(file).map(|i| i.language) {
        crate::capabilities::record(crate::capabilities::Capability::MicroRewrites, language);
    }
    let info = index
        .file(file)
        .ok_or_else(|| anyhow::anyhow!("{} is not in the index", file.display()))?;
    let language = info.language;

    if !supported(language) {
        return Err(Refusal::Unsupported {
            operation: rewrite.as_str().to_string(),
            language,
            because: "",
        }
        .into());
    }

    let source = crate::vfs::read_to_string(file)?;
    let parsed = Parsers::new().parse(language, &source)?;

    // Most rewrites replace one span.
    let replacements = match rewrite {
        Rewrite::InvertIf => vec![invert_if(&parsed, &source, offset, language)?],
        Rewrite::DeMorgan => vec![de_morgan(&parsed, &source, offset, language)?],
        Rewrite::GuardClause => vec![guard_clause(&parsed, &source, offset, language)?],
        Rewrite::HoistFunction => hoist_function(&parsed, &source, offset, language)?,
    };

    let before = replacements
        .first()
        .map(|(span, _)| span.text(&source).to_string())
        .unwrap_or_default();
    let mut edits = EditSet::new();
    for (span, replacement) in replacements {
        edits.add(
            file.to_path_buf(),
            Edit::new(span, replacement, rewrite.as_str().to_string()),
        );
    }

    Ok(RewritePlan {
        rewrite,
        edits,
        before,
    })
}

pub fn supported(language: Language) -> bool {
    matches!(
        language,
        Language::Rust
            | Language::Go
            | Language::Zig
            | Language::TypeScript
            | Language::Tsx
            | Language::Python
            | Language::Bash
            | Language::Java
    )
}

/// Move the nested function at `offset` to module scope.
fn hoist_function(
    parsed: &Parsed,
    source: &str,
    offset: usize,
    language: Language,
) -> Result<Vec<(Span, String)>> {
    if language != Language::Rust {
        return Err(Refusal::Unsupported {
            operation: "hoist-function".to_string(),
            language,
            because: "an inner function there can capture the enclosing scope, and \
                      hoisting it would change what its names mean",
        }
        .into());
    }
    let node = parsed
        .descendant_at(offset, offset)
        .ok_or_else(|| Refusal::Declined {
            detail: "nothing at that position".to_string(),
        })
        .map_err(anyhow::Error::from)?;

    let mut nested = node;
    while nested.kind() != "function_item" {
        nested = nested.parent().ok_or_else(|| {
            anyhow::Error::from(Refusal::Declined {
                detail: "that position is not inside a function".to_string(),
            })
        })?;
    }
    let outer = blocks::function_around(nested).ok_or_else(|| {
        anyhow::Error::from(Refusal::Declined {
            detail: "that function is already at module scope; point inside a nested one"
                .to_string(),
        })
    })?;
    let mut top = outer;
    while let Some(parent) = top.parent() {
        let module = parent.kind() == "source_file"
            || parent
                .parent()
                .is_some_and(|node| node.kind() == "mod_item");
        if module {
            break;
        }
        top = parent;
    }

    let name = nested
        .child_by_field_name("name")
        .map(|n| Span::from(n).text(source).to_string())
        .unwrap_or_default();
    let within = Span::from(top);
    let taken = top.parent().is_some_and(|module| {
        blocks::every(module).into_iter().any(|node| {
            blocks::is_name(node.kind())
                && !within.contains(Span::from(node))
                && Span::from(node).text(source) == name
        })
    });
    if taken {
        return Err(Refusal::Declined {
            detail: format!(
                "the module already uses the name `{name}`, so the hoisted function would collide \
             with it"
            ),
        }
        .into());
    }

    let moved = Span::from(nested);
    let mut local: Vec<String> = Vec::new();
    for item in blocks::every(outer) {
        if moved.contains(Span::from(item)) || item.id() == outer.id() {
            continue;
        }
        if item.kind() == "use_declaration" {
            local.extend(blocks::names_in(item, source));
        } else if item.kind().ends_with("_item") || item.kind() == "macro_definition" {
            local.extend(
                item.child_by_field_name("name")
                    .map(|node| Span::from(node).text(source).to_owned()),
            );
        }
    }
    let text = moved.text(source);
    let used = local.into_iter().find(|item| {
        *item != name
            && text
                .match_indices(item.as_str())
                .any(|(at, _)| crate::mentions::is_word_boundary(text, at, item.len()))
    });
    if let Some(item) = used {
        return Err(Refusal::Declined {
            detail: format!(
                "`{name}` uses `{item}`, which the function around it declares, so it would not \
                 find it at module scope"
            ),
        }
        .into());
    }

    let line_of = |at: usize| source[..at].rfind('\n').map_or(0, |found| found + 1);
    let mut from = line_of(nested.start_byte());
    let mut above = nested.prev_sibling();
    while let Some(node) = above {
        let kind = node.kind();
        let attached = kind.contains("comment") || kind == "attribute_item";
        let start = line_of(node.start_byte());
        let gap = source.get(node.end_byte()..from).unwrap_or_default();
        if !attached
            || !source[start..node.start_byte()].trim().is_empty()
            || gap.matches('\n').count() > 1
        {
            break;
        }
        from = start;
        above = node.prev_sibling();
    }
    let to = source[nested.end_byte()..]
        .find('\n')
        .map(|at| nested.end_byte() + at + 1)
        .unwrap_or(source.len());

    let indent = crate::edit::line_indent(source, top.start_byte());
    let text = blocks::reindent(parsed, source, Span::new(from, to), &indent);
    Ok(vec![
        (Span::new(from, blank_after(source, to)), String::new()),
        (
            Span::new(top.end_byte(), top.end_byte()),
            format!("\n\n{indent}{text}"),
        ),
    ])
}

/// The end of the run of blank lines starting at `from`.
fn blank_after(source: &str, from: usize) -> usize {
    let mut at = from;
    for line in source[from..].split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        at += line.len();
    }
    at
}

/// The pieces of an `if`, however the grammar spells them.
struct IfParts<'t> {
    condition: Node<'t>,
    body: Option<Node<'t>>,
    consequence: Span,
    alternative: Option<Span>,
    /// The `else` leads to another `if` and not to a block.
    chained: bool,
    otherwise: bool,
}

/// Locate an `if`'s condition and branches.
fn if_parts(node: Node<'_>) -> Option<IfParts<'_>> {
    let condition = condition_expression(node.child_by_field_name("condition")?);

    if let Some(consequence) = node
        .child_by_field_name("consequence")
        .or_else(|| node.child_by_field_name("body"))
    {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.named_children(&mut cursor).collect();
        let else_clause = node.child_by_field_name("alternative").or_else(|| {
            children
                .iter()
                .find(|c| c.kind().contains("else") || c.kind().contains("elif"))
                .copied()
        });
        return Some(IfParts {
            condition,
            body: Some(consequence),
            consequence: Span::from(consequence),
            alternative: else_clause.and_then(else_body_of).map(Span::from),
            chained: else_clause.is_some_and(continues_into_another_if),
            otherwise: else_clause.is_some(),
        });
    }

    // Bash: walk the children, using the keywords as boundaries.
    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).collect();

    let then_end = children
        .iter()
        .find(|c| c.kind() == "then")
        .map(|c| c.end_byte())?;
    let else_clause = children.iter().find(|c| c.kind().contains("else"));
    let fi_start = children
        .iter()
        .find(|c| c.kind() == "fi")
        .map(|c| c.start_byte());

    let consequence_end = else_clause
        .map(|c| c.start_byte())
        .or(fi_start)
        .unwrap_or(node.end_byte());

    let alternative = else_clause.and_then(|clause| {
        let mut inner = clause.walk();
        let kids: Vec<Node> = clause.children(&mut inner).collect();
        let start = kids
            .iter()
            .find(|c| c.kind() == "else")
            .map(|c| c.end_byte())?;
        Some(Span::new(start, clause.end_byte()))
    });

    Some(IfParts {
        condition,
        body: None,
        consequence: Span::new(then_end, consequence_end),
        alternative,
        chained: children.iter().any(|c| c.kind().contains("elif")),
        otherwise: children.iter().any(|c| c.kind().ends_with("_clause")),
    })
}

fn condition_expression(condition: Node<'_>) -> Node<'_> {
    match named(condition).as_slice() {
        [inner] if condition.kind().contains("parenthesized") => *inner,
        _ => condition,
    }
}

/// Reports whether this `else` leads to another `if` rather than to a block.
fn continues_into_another_if(clause: Node<'_>) -> bool {
    if clause.kind().contains("elif") || clause.kind().starts_with("if_") {
        return true;
    }
    if clause.kind().contains("block") {
        return false;
    }
    let mut cursor = clause.walk();
    let children: Vec<Node> = clause.named_children(&mut cursor).collect();
    children
        .iter()
        .any(|c| c.kind().starts_with("if_") || c.kind() == "if_expression")
}

/// Refuses an `if` whose test does more than answer yes or no.
fn require_plain_test(node: Node<'_>, source: &str, language: Language) -> Result<()> {
    let binds = named(node).iter().any(|child| child.kind() == "payload")
        || node
            .child_by_field_name("condition")
            .is_some_and(|condition| {
                blocks::every(condition)
                    .iter()
                    .any(|child| child.kind() == "let_condition")
            });
    if binds {
        return Err(Refusal::Declined {
            detail: "this `if` binds what it tested; there is no condition here to negate, and \
             the payload would have nothing to bind"
                .to_string(),
        }
        .into());
    }
    let tests = named(node)
        .iter()
        .filter(|child| {
            let before_then = source[node.start_byte()..child.start_byte()]
                .split_whitespace()
                .all(|word| word != "then");
            before_then && !child.kind().contains("clause")
        })
        .count();
    if language == Language::Bash && tests > 1 {
        return Err(Refusal::Declined {
            detail: "this `if` runs more than one command before `then`, so there is no single \
             condition to negate"
                .to_string(),
        }
        .into());
    }
    Ok(())
}

/// Swap an if/else's branches and negate its condition.
fn invert_if(
    parsed: &Parsed,
    source: &str,
    offset: usize,
    language: Language,
) -> Result<(Span, String)> {
    let node = enclosing_if(parsed, offset)
        .ok_or_else(|| Refusal::Declined {
            detail: "no `if` at that position".to_string(),
        })
        .map_err(anyhow::Error::from)?;
    require_plain_test(node, source, language)?;

    let parts = if_parts(node)
        .ok_or_else(|| anyhow::anyhow!("could not find the condition and branches"))?;
    if parts.chained {
        return Err(Refusal::Declined {
            detail: "this `if` continues into an `else if`; it reaches its later conditions only when this one is false, so swapping the branches would change \
             which of them run".to_string(),
        }
        .into());
    }
    let alternative = parts.alternative.ok_or_else(|| {
        anyhow::Error::from(Refusal::Declined {
            detail: "this `if` has no `else`; there is nothing to swap it with".to_string(),
        })
    })?;
    let negated = negate(parts.condition, source, language, Place::WholeTest);

    let whole = Span::from(node);
    let text = whole.text(source);
    let mut out = String::with_capacity(text.len());

    // Splice the three parts back in, so the spacing, keywords and comments between
    // them survive byte for byte.
    let base = whole.start;
    let cond = Span::from(parts.condition);
    let cons = parts.consequence;
    let alt = alternative;

    out.push_str(&text[..cond.start - base]);
    out.push_str(&negated);
    out.push_str(&text[cond.end - base..cons.start - base]);
    out.push_str(alt.text(source));
    out.push_str(&text[cons.end - base..alt.start - base]);
    out.push_str(cons.text(source));
    out.push_str(&text[alt.end - base..]);

    Ok((whole, out))
}

/// The block an else clause wraps, when the clause holds nothing else.
fn else_body_of(alternative: Node<'_>) -> Option<Node<'_>> {
    let wraps = matches!(
        alternative.kind(),
        "else_clause" | "block_expression" | "labeled_statement"
    );
    match named(alternative).as_slice() {
        [only] if wraps => else_body_of(*only),
        _ if !wraps && alternative.kind().contains("block") => Some(alternative),
        _ => None,
    }
}

/// Push a negation through a boolean operator.
fn de_morgan(
    parsed: &Parsed,
    source: &str,
    offset: usize,
    language: Language,
) -> Result<(Span, String)> {
    // tree-sitter-zig reads `!(a and b)` as an `error_union_type`.
    let unary = enclosing_kind(parsed, offset, |k| {
        k.contains("unary") || k.contains("not_operator") || k == "error_union_type"
    })
    .ok_or_else(|| Refusal::Declined {
        detail: "no negation at that position".to_string(),
    })
    .map_err(anyhow::Error::from)?;

    let span = Span::from(unary);
    let text = span.text(source);
    let (not_token, and_op, or_op) = boolean_spelling(language);
    if !text.trim_start().starts_with(not_token.trim()) {
        return Err(Refusal::Declined {
            detail: "the expression at that position is not a negation".to_string(),
        }
        .into());
    }

    let operand = named(unary)
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("could not find what is being negated"))?;
    let (left, op, right) = boolean_parts(bare(operand, source), source)
        .ok_or_else(|| Refusal::Declined {
            detail: "the negated expression is not an `and`/`or`".to_string(),
        })
        .map_err(anyhow::Error::from)?;

    let flipped = if Span::from(op).text(source) == and_op {
        or_op
    } else {
        and_op
    };
    let place = if is_tested(unary) {
        Place::PartOfTest
    } else {
        Place::Value
    };
    let rewritten = format!(
        "{}{}{flipped}{}{}",
        negate(left, source, language, place),
        &source[left.end_byte()..op.start_byte()],
        &source[op.end_byte()..right.start_byte()],
        negate(right, source, language, place)
    );

    // `!(a && b)` is one operand and `!a || !b` is two, and the negation took the brackets that
    // held them together with it.
    if unary.parent().is_some_and(|p| binds_operands(p.kind())) {
        if language == Language::Bash {
            return Err(Refusal::Declined {
                detail: "the result needs grouping to keep its meaning here, and `( … )` \
                 opens a subshell in shell"
                    .to_string(),
            }
            .into());
        }
        return Ok((span, format!("({rewritten})")));
    }
    Ok((span, rewritten))
}

/// Reports whether this node takes the expression inside it as its own operand.
fn binds_operands(kind: &str) -> bool {
    kind.contains("binary")
        || kind.contains("unary")
        || kind.contains("boolean_operator")
        || kind.contains("not_operator")
        || kind.contains("cast")
        || matches!(
            kind,
            "as_expression" | "satisfies_expression" | "await" | "await_expression"
        )
}

/// Turn a trailing whole-body `if` into an early return.
fn guard_clause(
    parsed: &Parsed,
    source: &str,
    offset: usize,
    language: Language,
) -> Result<(Span, String)> {
    let node = enclosing_if(parsed, offset)
        .ok_or_else(|| Refusal::Declined {
            detail: "no `if` at that position".to_string(),
        })
        .map_err(anyhow::Error::from)?;
    require_plain_test(node, source, language)?;

    let parts = if_parts(node)
        .ok_or_else(|| anyhow::anyhow!("could not find the condition and branches"))?;
    if parts.otherwise {
        return Err(Refusal::Declined {
            detail: "this `if` has an `else`; invert it instead of guarding".to_string(),
        }
        .into());
    }

    if node.child_by_field_name("initializer").is_some() {
        return Err(Refusal::Declined {
            detail: "this `if` declares a name its body uses, and that name ends with the `if`"
                .to_string(),
        }
        .into());
    }
    if let Some(body) = parts.body.filter(|_| {
        matches!(
            language,
            Language::TypeScript | Language::Tsx | Language::Go | Language::Java | Language::Zig
        )
    }) {
        if let Some(name) = blocks::clashes(body, Span::from(body), source) {
            return Err(Refusal::Declined {
                detail: format!(
                    "this body declares its own '{name}', and the code around it uses that name \
                     too, so the two would collide outside the `if`"
                ),
            }
            .into());
        }
    }

    let exit = early_exit(node, source, language)?;

    let negated = negate(parts.condition, source, language, Place::WholeTest);
    let body = strip_block(parts.consequence, source);
    let indent = crate::edit::line_indent(source, Span::from(node).start);

    // Reuse the source's own header: everything from the `if` keyword up to the body, with the
    // condition negated in place.
    let start = Span::from(node).start;
    let header = format!(
        "{}{negated}{}",
        &source[start..parts.condition.start_byte()],
        &source[parts.condition.end_byte()..parts.consequence.start]
    );
    let header = header.trim_end();

    // The body already sits one level past the `if`, so the file's own unit measures the
    // difference: tabs in Go, two spaces in most TypeScript.
    let unit = crate::edit::indent_unit(source);
    let guard = match language {
        Language::Python => format!("{header}\n{indent}{unit}{exit}\n"),
        Language::Bash => format!("{header}\n{indent}{unit}{exit}\n{indent}fi\n"),
        // Go's grammar accepts the semicolon, and nobody writes one.
        Language::Go => format!("{header} {{\n{indent}{unit}{exit}\n{indent}}}\n"),
        _ => format!("{header} {{\n{indent}{unit}{exit};\n{indent}}}\n"),
    };

    let body_text = blocks::reindent(parsed, source, body, &indent);
    Ok((Span::from(node), format!("{guard}{indent}{body_text}")))
}

/// How to skip the rest from here, when nothing after the `if` would be missed.
fn early_exit(node: Node<'_>, source: &str, language: Language) -> Result<&'static str> {
    let declined = |detail: &str| -> anyhow::Error {
        Refusal::Declined {
            detail: detail.to_string(),
        }
        .into()
    };
    let holds_statements = |kind: &str| is_statement_container(kind) || kind == "do_group";
    let mut current = node;
    while current
        .parent()
        .is_some_and(|parent| parent.kind() == "expression_statement")
    {
        current = current.parent().expect("just checked");
    }
    let in_a_shell_branch = |parent: Node<'_>| {
        language == Language::Bash
            && (parent.kind() == "if_statement" || parent.kind().ends_with("_clause"))
    };
    if !current
        .parent()
        .is_some_and(|parent| holds_statements(parent.kind()) || in_a_shell_branch(parent))
    {
        return Err(declined("the `if` has no enclosing block"));
    }
    while let Some(parent) = current.parent() {
        let kind = parent.kind();
        if kind == "async_block" {
            return Ok("return");
        }
        if holds_statements(kind) || in_a_shell_branch(parent) {
            let mut next = current.next_named_sibling();
            while next.is_some_and(|node| node.kind().contains("comment")) {
                next = next.and_then(|node| node.next_named_sibling());
            }
            let last = next.is_none_or(|node| {
                language == Language::Bash && matches!(node.kind(), "elif_clause" | "else_clause")
            });
            if !last {
                return Err(declined(
                    "the `if` is not the last statement in its block; returning early would \
                     skip the statements after it",
                ));
            }
        } else if (kind.contains("for") || kind.contains("while") || kind == "loop_expression")
            && current.kind() != "else_clause"
        {
            return Ok("continue");
        } else if is_function_definition(kind)
            || matches!(kind, "lambda_expression" | "closure_expression")
        {
            if declares_a_return_value(parent, source, language) {
                return Err(declined(
                    "this function returns a value, so an early exit needs one too, and \
                     what to return is not something this can decide",
                ));
            }
            return Ok("return");
        } else {
            let branch = kind.starts_with("if_")
                || kind == "elif_clause"
                || kind == "expression_statement"
                || kind == "else_clause"
                    && parent
                        .parent()
                        .is_some_and(|node| node.kind().starts_with("if_"));
            if !branch {
                return Err(declined(
                    "the code around this `if` decides what runs next, so leaving early could \
                     skip or repeat it",
                ));
            }
        }
        current = parent;
    }
    Err(declined(
        "this `if` is outside any function or loop, so there is nothing to leave early",
    ))
}

/// Reports whether this function declares that it returns something.
fn declares_a_return_value(function: Node<'_>, source: &str, language: Language) -> bool {
    // Every grammar in the set names the return type field, except Go, which calls it
    // `result`, and shell, which has none.
    for field in ["return_type", "result", "type"] {
        if let Some(node) = function.child_by_field_name(field) {
            let text = Span::from(node).text(source).trim();
            let nothing = match language {
                Language::Rust => text.is_empty() || text == "()",
                // Java and Zig both write "returns nothing" as a `void` that is present in the
                // source.
                Language::Zig | Language::Java => text == "void",
                Language::TypeScript | Language::Tsx => {
                    text.trim_start_matches(':').trim() == "void"
                }
                _ => text.is_empty(),
            };
            if !nothing {
                return true;
            }
        }
    }
    false
}

/// The innermost `if` construct containing `offset`.
fn enclosing_if<'a>(parsed: &'a Parsed, offset: usize) -> Option<Node<'a>> {
    enclosing_kind(parsed, offset, |k| {
        k.starts_with("if_") || k == "if_expression" || k == "if_statement"
    })
}

/// The innermost ancestor of the node at `offset` matching `predicate`.
fn enclosing_kind<'a>(
    parsed: &'a Parsed,
    offset: usize,
    predicate: impl Fn(&str) -> bool,
) -> Option<Node<'a>> {
    let mut node = parsed.root().descendant_for_byte_range(offset, offset)?;
    for _ in 0..12 {
        if node.is_named() && predicate(node.kind()) {
            return Some(node);
        }
        node = node.parent()?;
    }
    None
}

/// How a language spells negation and the boolean operators.
fn boolean_spelling(language: Language) -> (&'static str, &'static str, &'static str) {
    match language {
        Language::Python => ("not ", "and", "or"),
        // Zig writes the two logical operators as words, as Python does, and negates with a
        // sigil, as C does.
        Language::Zig => ("!", "and", "or"),
        // Shell negates a command with `!
        Language::Bash => ("! ", "&&", "||"),
        _ => ("!", "&&", "||"),
    }
}

/// What surrounds an expression about to be negated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    WholeTest,
    PartOfTest,
    Value,
}

/// The expression inside any wrapping parentheses.
fn bare<'t>(node: Node<'t>, source: &str) -> Node<'t> {
    let mut node = node;
    loop {
        let wrapped = !node.kind().contains("tuple")
            && !node.kind().contains("generator")
            && is_parenthesised(Span::from(node).text(source).trim());
        match named(node).as_slice() {
            [inner] if wrapped => node = *inner,
            _ => return node,
        }
    }
}

fn operands<'t>(node: Node<'t>) -> Option<(Node<'t>, Node<'t>, Node<'t>)> {
    let mut cursor = node.walk();
    let parts: Vec<Node<'t>> = node
        .children(&mut cursor)
        .filter(|child| !child.kind().contains("comment"))
        .collect();
    match parts.as_slice() {
        [left, op, right] if left.is_named() && !op.is_named() && right.is_named() => {
            Some((*left, *op, *right))
        }
        _ => None,
    }
}

fn boolean_parts<'t>(node: Node<'t>, source: &str) -> Option<(Node<'t>, Node<'t>, Node<'t>)> {
    operands(node)
        .filter(|(_, op, _)| matches!(Span::from(*op).text(source), "&&" | "||" | "and" | "or"))
}

fn compares(node: Node<'_>, source: &str) -> bool {
    node.kind() == "comparison_operator"
        || operands(node).is_some_and(|(_, op, _)| {
            matches!(
                Span::from(op).text(source),
                "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">="
            )
        })
}

fn negated_operand<'t>(node: Node<'t>, source: &str, language: Language) -> Option<Node<'t>> {
    let kind = node.kind();
    let (not_token, _, _) = boolean_spelling(language);
    let negates = kind.contains("unary")
        || matches!(
            kind,
            "not_operator" | "error_union_type" | "negated_command"
        );
    let spelled = Span::from(node).text(source).starts_with(not_token.trim());
    (negates && spelled).then(|| named(node).pop()).flatten()
}

/// Whether the value here only ever decides a branch.
fn is_tested(node: Node<'_>) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        let kind = parent.kind();
        let passes_through = kind.contains("parenthesized")
            || kind == "boolean_operator"
            || kind == "not_operator"
            || operands(parent).is_some_and(|(_, op, _)| matches!(op.kind(), "&&" | "||"));
        if !passes_through {
            return parent
                .child_by_field_name("condition")
                .is_some_and(|condition| condition.id() == current.id());
        }
        current = parent;
    }
    false
}

/// An expression a negation can sit in front of without brackets.
fn binds_tightly(node: Node<'_>) -> bool {
    let kind = node.kind();
    blocks::is_name(kind)
        || super::evaluation::is_place(kind)
        || matches!(
            kind,
            "call"
                | "call_expression"
                | "method_invocation"
                | "macro_invocation"
                | "scoped_identifier"
                | "await_expression"
                | "true"
                | "false"
                | "boolean_literal"
                | "this"
                | "self"
                | "command"
                | "test_command"
        )
}

/// The opposite comparison, where every pair of values gives exactly one of the two.
fn opposite(node: Node<'_>, source: &str, language: Language) -> Option<String> {
    let (left, op, right) = operands(node)?;
    let whole_numbers = language == Language::Rust
        && [left, right]
            .iter()
            .any(|side| side.kind() == "integer_literal");
    let words: Vec<&str> = Span::from(op).text(source).split_whitespace().collect();
    let flipped = match words.join(" ").as_str() {
        "==" => "!=",
        "!=" => "==",
        "===" => "!==",
        "!==" => "===",
        "is" => "is not",
        "is not" => "is",
        "in" => "not in",
        "not in" => "in",
        "<" if whole_numbers => ">=",
        ">=" if whole_numbers => "<",
        ">" if whole_numbers => "<=",
        "<=" if whole_numbers => ">",
        _ => return None,
    };
    Some(format!(
        "{}{flipped}{}",
        &source[left.start_byte()..op.start_byte()],
        &source[op.end_byte()..right.end_byte()]
    ))
}

/// Negate an expression, simplifying where the result is the same value.
fn negate(node: Node<'_>, source: &str, language: Language, place: Place) -> String {
    let node = bare(node, source);
    let text = Span::from(node).text(source);
    let (not_token, _, _) = boolean_spelling(language);

    if let Some(operand) = negated_operand(node, source, language) {
        let inner = bare(operand, source);
        let always_boolean = !matches!(
            language,
            Language::Python | Language::TypeScript | Language::Tsx
        ) || compares(inner, source)
            || negated_operand(inner, source, language).is_some();
        if place == Place::Value && !always_boolean {
            return format!("{not_token}{text}");
        }
        let inner_text = Span::from(inner).text(source);
        let alone = place == Place::WholeTest
            || binds_tightly(inner)
            || compares(inner, source)
            || negated_operand(inner, source, language).is_some();
        return if alone {
            inner_text.to_string()
        } else {
            format!("({inner_text})")
        };
    }
    if let Some(flipped) = opposite(node, source, language) {
        return flipped;
    }
    if language == Language::Bash && node.kind() == "list" {
        return format!("! {{ {text}; }}");
    }
    if language == Language::Bash && !text.contains("&&") && !text.contains("||")
        || binds_tightly(node)
    {
        format!("{not_token}{text}")
    } else {
        format!("{not_token}({text})")
    }
}

/// The statements inside a block, without its braces.
fn strip_block(span: Span, source: &str) -> Span {
    let text = span.text(source);
    let trimmed = text.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        let lead = text.len() - text.trim_start().len();
        let trail = text.len() - text.trim_end().len();
        return Span::new(span.start + lead + 1, span.end - trail - 1);
    }
    span
}

/// Reports whether one pair of brackets wraps the whole expression.
fn is_parenthesised(text: &str) -> bool {
    if !(text.starts_with('(') && text.ends_with(')')) {
        return false;
    }
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                // A bracket closing before the end leaves the outer pair unmatched.
                if depth == 0 && i + 1 != text.len() {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opposite_of(expression: &str, language: Language) -> String {
        let source = match language {
            Language::Python => format!("if {expression}:\n    pass\n"),
            _ => format!("fn f() {{ if {expression} {{}} }}\n"),
        };
        let parsed = Parsers::new().parse(language, &source).unwrap();
        let test = blocks::every(parsed.root())
            .into_iter()
            .find_map(|node| node.child_by_field_name("condition"))
            .unwrap();
        negate(test, &source, language, Place::WholeTest)
    }

    #[test]
    fn negation_cancels_a_double_negative() {
        assert_eq!(opposite_of("!ready", Language::Rust), "ready");
        assert_eq!(opposite_of("!(a && b)", Language::Rust), "a && b");
        assert_eq!(opposite_of("not ready", Language::Python), "ready");
    }

    #[test]
    fn negation_flips_only_a_comparison_with_one_opposite() {
        assert_eq!(opposite_of("a == b", Language::Rust), "a != b");
        assert_eq!(opposite_of("x < 3", Language::Rust), "x >= 3");
        assert_eq!(opposite_of("x < y", Language::Rust), "!(x < y)");
        assert_eq!(
            opposite_of("a < b < c", Language::Python),
            "not (a < b < c)"
        );
    }

    #[test]
    fn python_negation_uses_python_spelling() {
        assert_eq!(opposite_of("ready", Language::Python), "not ready");
        assert_eq!(opposite_of("x is None", Language::Python), "x is not None");
        assert_eq!(opposite_of("k in d", Language::Python), "k not in d");
    }

    #[test]
    fn negation_brackets_a_compound_expression() {
        assert_eq!(opposite_of("a && b", Language::Rust), "!(a && b)");
        assert_eq!(opposite_of("android", Language::Python), "not android");
    }

    #[test]
    fn parenthesis_detection_needs_a_matching_outer_pair() {
        assert!(is_parenthesised("(a && b)"));
        assert!(!is_parenthesised("(a) && (b)"));
        assert!(!is_parenthesised("a && b"));
    }

    #[test]
    fn rewrite_names_round_trip() {
        for rewrite in Rewrite::ALL {
            assert_eq!(Rewrite::from_name(rewrite.as_str()), Some(*rewrite));
            assert!(!rewrite.describe().is_empty());
        }
        assert_eq!(Rewrite::from_name("nonsense"), None);
    }
}
