//! Would moving or removing this code change when, or how often, it runs?

use super::{is_function_definition, Refusal};
use crate::lang::Language;
use crate::parse::Parsed;
use crate::span::Span;
use anyhow::Result;
use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Debug, Default, Clone)]
struct Effects {
    runs: bool,
    writes: bool,
    exits: bool,
    reads_place: bool,
    can_fail: bool,
    arithmetic: bool,
    inspects: bool,
    creates: bool,
    names: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Straight,
    Conditional,
    Repeated,
    Deferred,
}

struct Route<'t> {
    step: Step,
    crossed: Vec<Node<'t>>,
}

pub(crate) struct Evaluation<'a> {
    parsed: &'a Parsed,
    source: &'a str,
    language: Language,
}

fn children<'t>(node: Node<'t>) -> Vec<(Option<&'t str>, Node<'t>)> {
    let mut cursor = node.walk();
    let mut found = Vec::new();
    if cursor.goto_first_child() {
        loop {
            found.push((cursor.field_name(), cursor.node()));
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
    found
}

fn is_closure(kind: &str) -> bool {
    is_function_definition(kind)
        || matches!(kind, "lambda" | "closure_expression" | "lambda_expression")
}

fn is_comprehension(kind: &str) -> bool {
    kind.contains("comprehension") || kind == "generator_expression"
}

fn is_name(kind: &str) -> bool {
    matches!(kind, "identifier" | "shorthand_property_identifier")
}

pub(super) fn is_place(kind: &str) -> bool {
    matches!(
        kind,
        "attribute"
            | "subscript"
            | "member_expression"
            | "subscript_expression"
            | "selector_expression"
            | "index_expression"
            | "field_expression"
            | "field_access"
            | "array_access"
            | "slice_expression"
    )
}

fn is_index(kind: &str) -> bool {
    matches!(
        kind,
        "subscript" | "index_expression" | "array_access" | "slice_expression"
    )
}

fn creates_an_object(kind: &str) -> bool {
    is_comprehension(kind)
        || is_closure(kind)
        || matches!(
            kind,
            "list"
                | "dictionary"
                | "set"
                | "array"
                | "object"
                | "array_expression"
                | "struct_expression"
                | "composite_literal"
                | "struct_initializer"
                | "array_initializer"
        )
}

pub(super) fn bound_side<'t>(node: Node<'t>) -> Option<Node<'t>> {
    let kind = node.kind();
    if kind.contains("assignment")
        || matches!(
            kind,
            "short_var_declaration"
                | "for_statement"
                | "for_in_statement"
                | "range_clause"
                | "for_in_clause"
        )
    {
        return node.child_by_field_name("left");
    }
    match kind {
        "named_expression" | "variable_declarator" | "var_spec" | "enhanced_for_statement" => {
            node.child_by_field_name("name")
        }
        "let_declaration" | "for_expression" => node.child_by_field_name("pattern"),
        "update_expression" | "inc_statement" | "dec_statement" | "delete_statement" => node
            .child_by_field_name("argument")
            .or_else(|| node.named_child(0)),
        _ => None,
    }
}

fn declares(kind: &str) -> bool {
    matches!(
        kind,
        "let_declaration" | "variable_declarator" | "var_spec" | "short_var_declaration"
    )
}

impl<'a> Evaluation<'a> {
    pub(crate) fn new(parsed: &'a Parsed, source: &'a str, language: Language) -> Self {
        Self {
            parsed,
            source,
            language,
        }
    }

    fn text(&self, node: Node<'_>) -> &'a str {
        Span::from(node).text(self.source)
    }

    fn effects(&self, node: Node<'_>) -> Effects {
        let mut found = Effects::default();
        self.collect(node, false, &mut found);
        found
    }

    fn collect(&self, node: Node<'_>, called: bool, found: &mut Effects) {
        let kind = node.kind();
        if !node.is_named() {
            found.can_fail |= matches!(kind, "/" | "%" | "//" | "/=" | "%=" | "//=");
            found.inspects |= matches!(
                kind,
                "+" | "-"
                    | "*"
                    | "%"
                    | "=="
                    | "!="
                    | "<"
                    | ">"
                    | "<="
                    | ">="
                    | "in"
                    | "not"
                    | "not in"
            );
            found.arithmetic |= matches!(kind, "+" | "-" | "*" | "**" | "<<" | ">>" | "@");
            return;
        }
        if kind.contains("comment") || kind.contains("type_annotation") {
            return;
        }
        if is_name(kind) {
            found.names.insert(self.text(node).to_owned());
        }
        found.creates |= creates_an_object(kind);
        found.inspects |= matches!(
            kind,
            "interpolation" | "template_substitution" | "list_splat"
        );
        if is_closure(kind) {
            self.collect_closure(node, found);
            return;
        }
        if kind == "macro_invocation" {
            self.collect_macro(node, found);
            return;
        }
        let call = kind == "call"
            || kind == "call_expression"
            || kind == "method_invocation"
            || kind == "explicit_constructor_invocation"
            || kind == "builtin_function";
        found.runs |= call
            || kind.contains("await")
            || kind.contains("yield")
            || matches!(
                kind,
                "new_expression"
                    | "object_creation_expression"
                    | "print_statement"
                    | "exec_statement"
                    | "delete_statement"
                    | "send_statement"
            );
        found.exits |= matches!(
            kind,
            "return_statement"
                | "return_expression"
                | "break_statement"
                | "break_expression"
                | "continue_statement"
                | "continue_expression"
                | "raise_statement"
                | "throw_statement"
                | "assert_statement"
                | "try_expression"
        );
        if is_place(kind) && !called {
            found.reads_place = true;
            found.can_fail |= is_index(kind);
        }
        if let Some(bound) = bound_side(node) {
            found.writes = true;
            found.runs |= self.binds_a_place(bound);
        }
        for (field, child) in children(node) {
            let callee = call && matches!(field, Some("function" | "object"));
            self.collect(child, callee, found);
        }
    }

    fn collect_closure(&self, node: Node<'_>, found: &mut Effects) {
        if self.language == Language::Python {
            if let Some(parameters) = node.child_by_field_name("parameters") {
                self.collect(parameters, false, found);
            }
        }
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            if is_name(current.kind()) {
                found.names.insert(self.text(current).to_owned());
            }
            stack.extend(children(current).into_iter().map(|(_, child)| child));
        }
    }

    fn collect_macro(&self, node: Node<'_>, found: &mut Effects) {
        let text = self.text(node);
        let name = text.split('!').next().unwrap_or_default().trim();
        let arguments = text
            .split_once('!')
            .map(|(_, rest)| rest.trim())
            .and_then(|rest| rest.get(1..))
            .unwrap_or_default();
        let builds = matches!(
            name,
            "vec" | "format" | "matches" | "concat" | "stringify" | "line" | "file" | "env"
        );
        found.runs |= !builds || arguments.contains('(') && arguments.trim_end() != ")";
        found.creates |= name == "vec";
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            if is_name(current.kind()) {
                found.names.insert(self.text(current).to_owned());
            }
            stack.extend(children(current).into_iter().map(|(_, child)| child));
        }
    }

    fn binds_a_place(&self, bound: Node<'_>) -> bool {
        is_place(bound.kind())
            || matches!(bound.kind(), "unary_expression" | "pointer_expression")
            || matches!(
                bound.kind(),
                "expression_list" | "pattern_list" | "tuple_pattern" | "list_pattern"
            ) && children(bound)
                .into_iter()
                .any(|(_, child)| self.binds_a_place(child))
    }

    fn step(&self, child: Node<'_>, parent: Node<'_>) -> Step {
        let kind = parent.kind();
        let siblings = children(parent);
        let field = siblings
            .iter()
            .find(|(_, node)| node.id() == child.id())
            .and_then(|(field, _)| *field);
        let named: Vec<Node<'_>> = siblings
            .iter()
            .map(|(_, node)| *node)
            .filter(|node| node.is_named() && !node.kind().contains("comment"))
            .collect();
        let at = named.iter().position(|node| node.id() == child.id());
        if is_closure(kind) {
            let python_default = self.language == Language::Python && field == Some("parameters");
            return if python_default {
                Step::Straight
            } else {
                Step::Deferred
            };
        }
        if kind == "async_block" {
            return Step::Deferred;
        }
        if is_comprehension(kind)
            || kind.starts_with("while_")
            || matches!(kind, "do_statement" | "loop_expression")
        {
            return Step::Repeated;
        }
        if kind.starts_with("for_") && kind != "for_in_clause" || kind == "enhanced_for_statement" {
            let once = matches!(field, Some("right" | "value" | "initializer" | "left"))
                || matches!(child.kind(), "range_clause" | "for_clause");
            return if once { Step::Straight } else { Step::Repeated };
        }
        if kind == "if_statement" || kind == "if_expression" || kind == "elif_clause" {
            let first = matches!(field, Some("condition" | "initializer"));
            return if first {
                Step::Straight
            } else {
                Step::Conditional
            };
        }
        if kind == "conditional_expression" {
            return if at == Some(1) {
                Step::Straight
            } else {
                Step::Conditional
            };
        }
        if kind == "ternary_expression" {
            return if at == Some(0) {
                Step::Straight
            } else {
                Step::Conditional
            };
        }
        let branches = kind.starts_with("try_")
            || kind.ends_with("_case")
            || matches!(
                kind,
                "else_clause"
                    | "match_arm"
                    | "case_clause"
                    | "case_expression"
                    | "switch_case"
                    | "switch_default"
                    | "switch_rule"
                    | "switch_block_statement_group"
                    | "with_statement"
                    | "synchronized_statement"
            );
        if branches {
            return Step::Conditional;
        }
        let short_circuits = siblings.iter().any(|(_, node)| {
            matches!(
                node.kind(),
                "&&" | "||" | "??" | "and" | "or" | "orelse" | "catch"
            )
        });
        if short_circuits && at != Some(0) {
            return Step::Conditional;
        }
        if kind == "comparison_operator" && at.is_some_and(|at| at > 1) {
            return Step::Conditional;
        }
        let optional = kind == "call_expression"
            && field == Some("arguments")
            && self.source[parent.start_byte()..child.start_byte()].contains("?.");
        if optional {
            return Step::Conditional;
        }
        Step::Straight
    }

    fn route<'t>(&self, from: Node<'t>, top: Node<'t>) -> Option<Route<'t>> {
        let mut route = Route {
            step: Step::Straight,
            crossed: Vec::new(),
        };
        let mut current = from;
        while current.id() != top.id() {
            let parent = current.parent()?;
            let step = self.step(current, parent);
            route.step = route.step.max(step);
            if step >= Step::Repeated {
                route.crossed.push(parent);
            } else {
                for (field, sibling) in children(parent) {
                    if sibling.id() == current.id() {
                        break;
                    }
                    let callee = field == Some("function")
                        || field == Some("object") && parent.kind() == "method_invocation";
                    if !callee || self.effects(sibling).runs {
                        route.crossed.push(sibling);
                    }
                }
            }
            current = parent;
        }
        Some(route)
    }

    fn always_reached(&self, site: Node<'_>, block: Node<'_>, after: Node<'_>) -> bool {
        let mut current = site;
        while current.id() != block.id() {
            let Some(parent) = current.parent() else {
                return false;
            };
            let condition = parent.kind() == "while_expression"
                && parent
                    .child_by_field_name("condition")
                    .is_some_and(|node| node.id() == current.id());
            if self.step(current, parent) != Step::Straight && !condition {
                return false;
            }
            let leaves = children(parent)
                .into_iter()
                .map(|(_, node)| node)
                .take_while(|node| node.id() != current.id())
                .filter(|node| node.start_byte() >= after.end_byte())
                .any(|node| self.effects(node).exits);
            if leaves {
                return false;
            }
            current = parent;
        }
        true
    }

    fn reads_only_shared_places(&self, value: Node<'_>) -> bool {
        let Some(function) = self.function_around(value) else {
            return false;
        };
        let Some(parameters) = function.child_by_field_name("parameters") else {
            return false;
        };
        let mut stack = vec![value];
        while let Some(node) = stack.pop() {
            if is_place(node.kind()) {
                let mut base = node;
                while is_place(base.kind()) {
                    let Some(inner) = base.named_child(0) else {
                        return false;
                    };
                    base = inner;
                }
                let name = self.text(base);
                let shared = children(parameters).into_iter().any(|(_, parameter)| {
                    let text = self.text(parameter);
                    let bound = parameter
                        .child_by_field_name("pattern")
                        .map_or(text.trim_start_matches('&'), |node| self.text(node));
                    bound == name && !text.contains("mut")
                });
                let declared = self.count_declarations(function, name, Span::from(parameters));
                if !shared || declared > 0 {
                    return false;
                }
            }
            stack.extend(children(node).into_iter().map(|(_, child)| child));
        }
        true
    }

    fn writes_name(&self, region: Node<'_>, name: &str, without: Option<Span>) -> bool {
        self.count_writes(region, name, without) > 0
    }

    fn count_writes(&self, region: Node<'_>, name: &str, without: Option<Span>) -> usize {
        let mut count = 0;
        let mut stack = vec![region];
        while let Some(node) = stack.pop() {
            let own = node.id() != region.id() && is_closure(node.kind()) && self.owns(node, name);
            if without == Some(Span::from(node)) || own {
                continue;
            }
            let bound = bound_side(node).is_some_and(|bound| self.mentions(bound, name));
            count += usize::from(bound || self.lends(node, name));
            stack.extend(children(node).into_iter().map(|(_, child)| child));
        }
        count
    }

    fn count_declarations(&self, region: Node<'_>, name: &str, without: Span) -> usize {
        let mut count = 0;
        let mut stack = vec![region];
        while let Some(node) = stack.pop() {
            let own = node.id() != region.id() && is_closure(node.kind()) && self.owns(node, name);
            if without == Span::from(node) || own {
                continue;
            }
            let declared = declares(node.kind())
                && bound_side(node).is_some_and(|bound| self.mentions(bound, name));
            count += usize::from(declared);
            stack.extend(children(node).into_iter().map(|(_, child)| child));
        }
        count
    }

    fn mentions(&self, node: Node<'_>, name: &str) -> bool {
        if is_place(node.kind()) {
            return false;
        }
        is_name(node.kind()) && self.text(node) == name
            || children(node)
                .into_iter()
                .any(|(_, child)| self.mentions(child, name))
    }

    fn lends(&self, node: Node<'_>, name: &str) -> bool {
        let text = self.text(node);
        match self.language {
            Language::Rust if node.kind() == "reference_expression" => text
                .strip_prefix("&mut ")
                .is_some_and(|rest| rest.trim() == name),
            Language::Go | Language::Zig if node.kind() == "unary_expression" => text
                .strip_prefix('&')
                .is_some_and(|rest| rest.trim() == name),
            _ => false,
        }
    }

    fn function_around<'t>(&self, node: Node<'t>) -> Option<Node<'t>> {
        let mut current = node.parent();
        while let Some(candidate) = current {
            if is_closure(candidate.kind()) {
                return Some(candidate);
            }
            current = candidate.parent();
        }
        None
    }

    fn a_call_may_change(&self, site: Node<'_>, name: &str) -> bool {
        let here = self.function_around(site).map(|node| node.id());
        let mut stack = vec![self.parsed.root()];
        while let Some(node) = stack.pop() {
            if self.lends(node, name) {
                return true;
            }
            let writes = !declares(node.kind())
                && bound_side(node).is_some_and(|bound| self.mentions(bound, name));
            if writes {
                let around = self.function_around(node);
                let elsewhere = around.map(|node| node.id()) != here;
                if elsewhere && around.is_some_and(|function| !self.owns(function, name)) {
                    return true;
                }
            }
            stack.extend(children(node).into_iter().map(|(_, child)| child));
        }
        false
    }

    fn owns(&self, function: Node<'_>, name: &str) -> bool {
        let parameters = function.child_by_field_name("parameters");
        if parameters.is_some_and(|node| self.mentions(node, name)) {
            return true;
        }
        let mut shared = false;
        let mut declared = false;
        let mut stack = vec![function];
        while let Some(node) = stack.pop() {
            shared |= matches!(node.kind(), "global_statement" | "nonlocal_statement")
                && self.mentions(node, name);
            declared |= declares(node.kind())
                && bound_side(node).is_some_and(|bound| self.mentions(bound, name));
            stack.extend(children(node).into_iter().map(|(_, child)| child));
        }
        declared || self.language == Language::Python && !shared
    }

    fn crossing(&self, value: &Effects, site: Node<'_>, crossed: &[Node<'_>]) -> Option<String> {
        for node in crossed {
            let passed = self.effects(*node);
            let at = node.start_position().row + 1;
            let moves_an_effect = value.runs || value.writes;
            if passed.runs || passed.exits {
                if moves_an_effect || value.reads_place || value.can_fail {
                    return Some(format!(
                        "the code at line {at} runs between the two places, so the order would change"
                    ));
                }
                let mutable = value.inspects
                    && matches!(
                        self.language,
                        Language::Python | Language::TypeScript | Language::Tsx
                    );
                let changed = value.names.iter().find(|name| {
                    mutable && passed.names.contains(*name) || self.a_call_may_change(site, name)
                });
                if let Some(name) = changed {
                    return Some(format!("the code at line {at} may change '{name}'"));
                }
            }
            if moves_an_effect {
                if passed.reads_place {
                    return Some(format!(
                        "the code at line {at} reads a value the moved code may change"
                    ));
                }
                let changed = passed
                    .names
                    .iter()
                    .find(|name| self.a_call_may_change(site, name));
                if let Some(name) = changed {
                    return Some(format!("the moved code may change '{name}' at line {at}"));
                }
            }
            let written = value
                .names
                .iter()
                .find(|name| self.writes_name(*node, name, None));
            if let Some(name) = written {
                return Some(format!("'{name}' changes at line {at}"));
            }
        }
        None
    }

    pub(crate) fn inline_variable(
        &self,
        name: &str,
        declaration: Span,
        value: Node<'_>,
        uses: &[Span],
    ) -> Result<()> {
        let mut effects = self.effects(value);
        let refuse = |why: String| -> Result<()> {
            Err(Refusal::Declined {
                detail: format!("inlining '{name}' would change behaviour: {why}"),
            }
            .into())
        };
        let root = self.parsed.root();
        let Some(mut statement) =
            root.descendant_for_byte_range(declaration.start, declaration.end)
        else {
            return Ok(());
        };
        while let Some(parent) = statement.parent() {
            if super::is_statement_container(parent.kind()) {
                break;
            }
            statement = parent;
        }
        let Some(block) = statement.parent() else {
            return Ok(());
        };
        if self.language == Language::Rust {
            effects.reads_place &= !self.reads_only_shared_places(value);
            effects.can_fail &= !uses
                .iter()
                .filter_map(|span| root.descendant_for_byte_range(span.start, span.end))
                .any(|site| self.always_reached(site, block, statement));
        }
        if effects.creates && uses.len() > 1 {
            return refuse("each use would get its own copy of the value".to_owned());
        }
        let scope = self.function_around(statement).unwrap_or(root);
        let again = self.count_writes(scope, name, Some(Span::from(statement)));
        let shadows = self.count_declarations(scope, name, Span::from(statement));
        if again > shadows {
            return refuse(format!("a later line writes '{name}' again"));
        }
        for span in uses {
            let Some(site) = root.descendant_for_byte_range(span.start, span.end) else {
                continue;
            };
            if !Span::from(block).contains(*span) {
                return refuse("a use sits outside the block holding the binding".to_owned());
            }
            let Some(route) = self.route(site, block) else {
                continue;
            };
            let mut crossed = route.crossed;
            crossed.retain(|node| node.start_byte() >= statement.end_byte());
            let exits = crossed.iter().any(|node| self.effects(*node).exits);
            let moves_an_effect = effects.runs || effects.writes;
            if route.step > Step::Straight || exits {
                if moves_an_effect || effects.can_fail {
                    return refuse(format!(
                        "line {} may evaluate the value more than once, or never",
                        site.start_position().row + 1
                    ));
                }
                if effects.creates && route.step >= Step::Repeated {
                    return refuse("each pass would get its own copy of the value".to_owned());
                }
            }
            if route.step == Step::Deferred {
                let rewritten = effects.names.iter().find(|read| {
                    self.count_writes(scope, read, None) > 1 || self.a_call_may_change(site, read)
                });
                if let Some(read) = rewritten {
                    return refuse(format!("'{read}' may change before the use runs"));
                }
            }
            if let Some(why) = self.crossing(&effects, site, &crossed) {
                return refuse(why);
            }
        }
        Ok(())
    }

    pub(crate) fn extract_variable(
        &self,
        expression: Node<'_>,
        statement: Node<'_>,
        targets: &[Span],
    ) -> Result<()> {
        let effects = self.effects(expression);
        let refuse = |why: String| -> Result<()> {
            Err(Refusal::Declined {
                detail: format!("extracting this expression would change behaviour: {why}"),
            }
            .into())
        };
        let moves_an_effect = effects.runs || effects.writes;
        if targets.len() > 1 {
            if moves_an_effect || effects.creates {
                return refuse("every occurrence evaluates it separately".to_owned());
            }
            let last = targets.iter().map(|span| span.end).max().unwrap_or(0);
            let mut between = Vec::new();
            let mut current = Some(statement);
            while let Some(node) = current.filter(|node| node.start_byte() < last) {
                between.push(node);
                current = node.next_named_sibling();
            }
            for node in &between {
                let written = effects
                    .names
                    .iter()
                    .find(|name| self.writes_name(*node, name, None));
                if let Some(name) = written {
                    return refuse(format!("'{name}' changes between the occurrences"));
                }
            }
            if effects.reads_place && between.iter().any(|node| self.effects(*node).runs) {
                return refuse("code between the occurrences may change what it reads".to_owned());
            }
        }
        let Some(route) = self.route(expression, statement) else {
            return Ok(());
        };
        if route.step > Step::Straight {
            let total = matches!(
                self.language,
                Language::Go | Language::TypeScript | Language::Tsx
            );
            if moves_an_effect
                || effects.reads_place
                || effects.can_fail
                || effects.arithmetic && !total
                || effects.creates && route.step >= Step::Repeated
            {
                return refuse(
                    "the program evaluates it only on some paths, or more than once".to_owned(),
                );
            }
        }
        match self.crossing(&effects, expression, &route.crossed) {
            Some(why) => refuse(why),
            None => Ok(()),
        }
    }

    pub(crate) fn inline_call(
        &self,
        function: &str,
        body: Node<'_>,
        uses: &[(usize, Span)],
        caller: &Evaluation<'_>,
        arguments: &[Span],
    ) -> Result<()> {
        let refuse = |why: &str| -> Result<()> {
            Err(Refusal::Declined {
                detail: format!("inlining '{function}' would change behaviour: {why}"),
            }
            .into())
        };
        let root = caller.parsed.root();
        let passed: Vec<Effects> = arguments
            .iter()
            .map(|span| {
                root.descendant_for_byte_range(span.start, span.end)
                    .map(|node| caller.effects(node))
                    .unwrap_or_default()
            })
            .collect();
        let site = arguments
            .first()
            .and_then(|span| root.descendant_for_byte_range(span.start, span.end));
        let any_runs = passed.iter().any(|effects| effects.runs || effects.writes);
        let matters = |effects: &Effects| {
            effects.runs
                || effects.writes
                || effects.can_fail
                || effects.creates
                || any_runs
                    && (effects.reads_place
                        || site.is_some_and(|site| {
                            effects
                                .names
                                .iter()
                                .any(|name| caller.a_call_may_change(site, name))
                        }))
        };
        let mut ordered = uses.to_vec();
        ordered.sort_by_key(|(_, span)| span.start);
        let order: Vec<usize> = ordered
            .iter()
            .filter(|(at, _)| passed.get(*at).is_some_and(matters))
            .map(|(at, _)| *at)
            .collect();
        if order.windows(2).any(|pair| pair[0] > pair[1]) {
            return refuse("the body uses the arguments in a different order");
        }
        for (at, span) in &ordered {
            let Some(effects) = passed.get(*at) else {
                continue;
            };
            let Some(node) = body.descendant_for_byte_range(span.start, span.end) else {
                continue;
            };
            let Some(route) = self.route(node, body) else {
                continue;
            };
            if matters(effects) && route.step > Step::Straight {
                return refuse("the body does not always evaluate the argument exactly once");
            }
            let before = route.crossed.iter().map(|node| self.effects(*node));
            for crossed in before {
                let shared = effects.runs
                    && (crossed.reads_place
                        || crossed
                            .names
                            .iter()
                            .any(|name| self.a_call_may_change(body, name)));
                let changed = site.is_some_and(|site| {
                    effects
                        .names
                        .iter()
                        .any(|name| caller.a_call_may_change(site, name))
                });
                if crossed.runs && (matters(effects) || effects.reads_place || changed) || shared {
                    return refuse("the body does other work before it uses the argument");
                }
            }
        }
        Ok(())
    }

    pub(crate) fn delete(&self, name: &str, declaration: Span) -> Result<()> {
        let Some(mut node) = self
            .parsed
            .root()
            .descendant_for_byte_range(declaration.start, declaration.end)
        else {
            return Ok(());
        };
        if let Some(parent) = node.parent().filter(|p| p.kind() == "decorated_definition") {
            node = parent;
        }
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            let kind = current.kind();
            if kind == "decorator" && !self.only_marks(current) {
                return self.refuse_delete(name, current);
            }
            if matches!(kind, "const_item" | "static_item") {
                continue;
            }
            if is_closure(kind) {
                if self.language == Language::Python {
                    stack.extend(current.child_by_field_name("parameters"));
                }
                continue;
            }
            let members = matches!(kind, "class_body" | "class_definition" | "block")
                && self.language == Language::Python;
            let declared = matches!(
                kind,
                "decorated_definition" | "class_declaration" | "class_body"
            );
            if members || declared {
                stack.extend(children(current).into_iter().map(|(_, child)| child));
                continue;
            }
            let instance_field = matches!(kind, "public_field_definition" | "field_declaration")
                && current.id() != node.id()
                && !self
                    .text(current)
                    .split('=')
                    .next()
                    .is_some_and(|head| head.split_whitespace().any(|word| word == "static"));
            if kind == "decorator" || instance_field {
                continue;
            }
            if self.effects(current).runs {
                return self.refuse_delete(name, current);
            }
        }
        Ok(())
    }

    pub(crate) fn runs(&self, node: Node<'_>) -> bool {
        self.effects(node).runs
    }

    /// Where code other than the declaration gives `name` a value.
    pub(crate) fn changed_at(&self, name: &str, declaration: Option<Span>) -> Option<usize> {
        self.changes(name, declaration).into_iter().next()
    }

    pub(crate) fn changes(&self, name: &str, declaration: Option<Span>) -> Vec<usize> {
        let mut found = Vec::new();
        let mut stack = vec![self.parsed.root()];
        while let Some(node) = stack.pop() {
            stack.extend(children(node).into_iter().map(|(_, child)| child));
            let lent = self.lends(node, name);
            let bound = bound_side(node)
                .filter(|_| !declares(node.kind()))
                .filter(|bound| self.mentions(*bound, name));
            if !lent && bound.is_none() {
                continue;
            }
            let declares_it = bound.is_some_and(|bound| {
                declaration.is_some_and(|span| Span::from(bound).contains(span))
            });
            let mut around = self.function_around(node);
            let mut local = false;
            while let Some(function) = around {
                local |= self.owns(function, name);
                around = self.function_around(function);
            }
            if !declares_it && !local {
                found.push(node.start_byte());
            }
        }
        found
    }

    pub(crate) fn acts(&self, node: Node<'_>) -> bool {
        let found = self.effects(node);
        found.runs || found.writes
    }

    /// The first place loading this file does more than declare names and their values.
    pub(crate) fn acts_on_load(&self) -> Option<usize> {
        children(self.parsed.root())
            .into_iter()
            .map(|(_, node)| node)
            .find(|node| {
                let inner = node.named_child(0).unwrap_or(*node);
                let sets_a_name = inner.kind().contains("assignment")
                    && bound_side(inner).is_some_and(|bound| !self.binds_a_place(bound));
                let declares = node.kind().contains("declaration")
                    || node.kind() == "export_statement" && inner.kind().contains("declaration");
                !sets_a_name && !declares && self.statement_runs(*node)
            })
            .map(|node| node.start_byte())
    }

    /// Whether loading this file as a module runs code beyond declaring names.
    pub(crate) fn runs_on_load(&self) -> bool {
        children(self.parsed.root())
            .into_iter()
            .any(|(_, node)| self.statement_runs(node))
    }

    fn statement_runs(&self, node: Node<'_>) -> bool {
        let kind = node.kind();
        if !node.is_named()
            || is_closure(kind)
            || kind.contains("comment")
            || kind.contains("import")
            || matches!(kind, "interface_declaration" | "type_alias_declaration")
        {
            return false;
        }
        if kind == "export_statement" {
            return ["declaration", "value"]
                .iter()
                .filter_map(|field| node.child_by_field_name(field))
                .any(|child| self.statement_runs(child));
        }
        if matches!(
            kind,
            "class_definition"
                | "class_declaration"
                | "abstract_class_declaration"
                | "decorated_definition"
        ) {
            return self.delete("", Span::from(node)).is_err();
        }
        let only_as_a_script = kind == "if_statement"
            && node
                .child_by_field_name("condition")
                .is_some_and(|condition| self.text(condition).starts_with("__name__"));
        let found = self.effects(node);
        !only_as_a_script && (found.runs || found.exits)
    }

    fn only_marks(&self, decorator: Node<'_>) -> bool {
        if self.language != Language::Python {
            return false;
        }
        let text = self.text(decorator).trim_start_matches('@');
        let callee = text.split('(').next().unwrap_or_default().trim();
        let last = callee.rsplit('.').next().unwrap_or_default();
        matches!(
            last,
            "staticmethod"
                | "classmethod"
                | "property"
                | "setter"
                | "getter"
                | "deleter"
                | "dataclass"
                | "abstractmethod"
                | "overload"
                | "override"
                | "final"
                | "cache"
                | "lru_cache"
                | "cached_property"
                | "wraps"
        )
    }

    fn refuse_delete(&self, name: &str, at: Node<'_>) -> Result<()> {
        Err(Refusal::Declined {
            detail: format!(
                "deleting '{name}' would change behaviour: line {} runs code when the program \
                 reaches this declaration. Keep or remove that call first",
                at.start_position().row + 1
            ),
        }
        .into())
    }
}
