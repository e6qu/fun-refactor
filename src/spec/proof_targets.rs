use crate::{lang::Language, parse::Parsers};
use anyhow::{bail, Context, Result};
use std::ops::Range;
use tree_sitter::Node;

#[derive(Clone, Debug)]
pub(super) struct Region {
    pub name: String,
    pub short_name: String,
    pub marker: String,
    pub content: Range<usize>,
    pub line: usize,
    pub theorem: String,
}

#[derive(Debug)]
pub(super) struct Source {
    pub regions: Vec<Region>,
    pub theorems: usize,
}

struct Declaration {
    name: String,
    short_name: String,
    body_start: usize,
    tactics: Range<usize>,
    boundary: usize,
    theorem: String,
}

fn qualified(namespace: &str, name: &str) -> String {
    if let Some(absolute) = name.strip_prefix("_root_.") {
        absolute.into()
    } else if namespace.is_empty() {
        name.into()
    } else {
        format!("{namespace}.{name}")
    }
}

fn definition(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "definition" {
        return Some(node);
    }
    if node.kind() == "declaration" {
        let mut cursor = node.walk();
        let found = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "definition");
        return found;
    }
    None
}

pub(super) fn inspect(source: &str) -> Result<Source> {
    if source.len() > 1024 * 1024 {
        bail!("proof discovery source exceeds 1 MiB.");
    }
    let parsed = Parsers::new().parse(Language::Lean, source)?;
    if parsed.has_errors() {
        bail!("fr cannot parse this Lean source for proof discovery; no targets were inferred.");
    }
    let mut cursor = parsed.root().walk();
    let commands = parsed
        .root()
        .named_children(&mut cursor)
        .filter(|node| node.kind() != "comment")
        .collect::<Vec<_>>();
    let mut namespace = String::new();
    let mut scopes = Vec::new();
    let mut declarations = Vec::new();
    let mut theorems = 0;
    for (index, command) in commands.iter().copied().enumerate() {
        match command.kind() {
            "namespace" => {
                // A hidden `_name` gives every dotted component this field.
                let mut name_cursor = command.walk();
                let mut names = command.children_by_field_name("name", &mut name_cursor);
                let first = names.next().context("namespace lacks a name")?;
                let last = names.last().unwrap_or(first);
                scopes.push(namespace.clone());
                namespace = qualified(&namespace, &source[first.start_byte()..last.end_byte()]);
            }
            "section" => scopes.push(namespace.clone()),
            "end" => {
                namespace = scopes
                    .pop()
                    .context("proof discovery found an unmatched end")?;
            }
            _ => {}
        }
        let Some(node) = definition(command) else {
            continue;
        };
        let Some(kind) = node.child_by_field_name("kind") else {
            continue;
        };
        if !matches!(&source[kind.byte_range()], "theorem" | "lemma") {
            continue;
        }
        theorems += 1;
        let Some(body) = node
            .child_by_field_name("body")
            .filter(|body| body.kind() == "by")
        else {
            continue;
        };
        let name = node
            .child_by_field_name("name")
            .context("theorem lacks a name")?;
        let mut body_cursor = body.walk();
        let tactics = body
            .named_children(&mut body_cursor)
            .filter(|node| node.kind() != "comment")
            .collect::<Vec<_>>();
        let first = tactics.first().context("proof body has no tactic")?;
        let last = tactics.last().context("proof body has no tactic")?;
        let short_name = source[name.byte_range()].to_string();
        let header = source[node.start_byte()..body.start_byte()].trim_end();
        let theorem = header
            .strip_suffix(":=")
            .context("theorem lacks its assignment boundary")?
            .trim_end()
            .to_string();
        let mut declaration_cursor = node.walk();
        let suffix = node
            .named_children(&mut declaration_cursor)
            .find(|child| child.start_byte() >= body.end_byte() && child.kind() != "comment")
            .map(|child| child.start_byte());
        declarations.push(Declaration {
            name: qualified(&namespace, &short_name),
            short_name,
            body_start: body.start_byte() + 2,
            tactics: first.start_byte()..last.end_byte(),
            boundary: suffix.unwrap_or_else(|| {
                commands
                    .get(index + 1)
                    .map_or(source.len(), |next| next.start_byte())
            }),
            theorem,
        });
    }

    // Layout scanning consumes leading line comments; recover markers outside literals.
    let mut opaque = Vec::new();
    let mut pending = vec![parsed.root()];
    while let Some(node) = pending.pop() {
        if matches!(
            node.kind(),
            "string" | "interpolated_string" | "char" | "escaped_identifier" | "syntax_quotation"
        ) || (node.kind() == "comment" && source[node.byte_range()].starts_with("/-"))
        {
            opaque.push(node.byte_range());
        } else {
            let mut cursor = node.walk();
            pending.extend(node.named_children(&mut cursor));
        }
    }
    opaque.sort_by_key(|span| span.start);
    let mut comments = Vec::new();
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let start = offset + line.len() - trimmed.len();
        let previous = opaque.partition_point(|span| span.start <= start);
        let inside = previous > 0 && start < opaque[previous - 1].end;
        if !inside
            && (trimmed.starts_with("-- fr:proof-begin ")
                || trimmed.starts_with("-- fr:proof-end "))
        {
            comments.push(start..offset + line.trim_end_matches(['\r', '\n']).len());
        }
        offset += line.len();
    }
    let mut open: Option<(String, usize, usize, usize)> = None;
    let mut regions = Vec::new();
    for comment in comments {
        let text = source[comment.clone()].trim_end();
        let line_start = source[..comment.start]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        if !source[line_start..comment.start].trim().is_empty() {
            bail!("proof region markers must occupy their own lines.");
        }
        if let Some(name) = text.strip_prefix("-- fr:proof-begin ") {
            if name.is_empty() || name.chars().any(char::is_control) {
                bail!("proof region marker has an empty or invalid name.");
            }
            if open.is_some() {
                bail!("formal model has a nested proof region inside `{name}`.");
            }
            let newline = source[comment.end..]
                .find('\n')
                .context("proof region has no body line")?;
            let start = comment.end + newline + 1;
            let line = source[..start]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1;
            open = Some((name.into(), comment.start, start, line));
        } else if let Some(end_name) = text.strip_prefix("-- fr:proof-end ") {
            let (marker, begin, start, line) = open
                .take()
                .context("proof region end has no matching begin")?;
            if marker != end_name {
                bail!("proof region `{marker}` has a mismatched end `{end_name}`.");
            }
            let declaration = declarations
                .iter()
                .find(|item| item.body_start <= begin && comment.end <= item.boundary)
                .context("proof region must belong to a named theorem or lemma with a by body")?;
            if start > declaration.tactics.start || line_start < declaration.tactics.end {
                bail!("proof region must enclose the theorem's complete by body.");
            }
            if declaration.name.len() > 512 || declaration.name.chars().any(char::is_control) {
                bail!("qualified proof target exceeds 512 UTF-8 bytes or contains control characters.");
            }
            if regions
                .iter()
                .any(|region: &Region| region.name == declaration.name)
            {
                bail!(
                    "formal model has duplicate proof region for `{}`.",
                    declaration.name
                );
            }
            regions.push(Region {
                name: declaration.name.clone(),
                short_name: declaration.short_name.clone(),
                marker,
                content: start..line_start,
                line,
                theorem: declaration.theorem.clone(),
            });
        }
    }
    if let Some((name, ..)) = open {
        bail!("formal model has no end marker for proof `{name}`.");
    }
    Ok(Source { regions, theorems })
}

pub(super) fn resolve(source: &str, requested: &str) -> Result<Region> {
    let inspected = inspect(source)?;
    if let Some(region) = inspected
        .regions
        .iter()
        .find(|region| region.name == requested)
    {
        return Ok(region.clone());
    }
    let matches = inspected
        .regions
        .iter()
        .filter(|region| region.marker == requested || region.short_name == requested)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [region] => Ok((*region).clone()),
        [] => bail!("no editable proof region for `{requested}`; use `fr proof list` on the Lean file or package and copy its target. Proof commands require explicit fr:proof-begin/end regions."),
        _ => bail!("ambiguous proof target `{requested}`; use a qualified target: {}", matches.iter().map(|region| region.name.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

pub(super) fn without_proofs(source: &str) -> Result<String> {
    if !source.contains("fr:proof-begin ") && !source.contains("fr:proof-end ") {
        return Ok(source.into());
    }
    let inspected = inspect(source)?;
    let mut result = String::new();
    let mut offset = 0;
    for region in inspected.regions {
        result.push_str(&source[offset..region.content.start]);
        offset = region.content.end;
    }
    result.push_str(&source[offset..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{inspect, resolve, without_proofs};

    fn theorem(name: &str, marker: &str) -> String {
        format!("theorem {name} (n : Nat) : n = n := by\n  -- fr:proof-begin {marker}\n  sorry\n  -- fr:proof-end {marker}\n")
    }

    #[test]
    fn namespace_and_section_identity_preserve_unique_legacy_aliases() {
        let source = format!("namespace Outer\nsection Hidden\nnamespace Inner\n{}end Inner\nend Hidden\n{}end Outer\n", theorem("same", "first"), theorem("same", "second"));
        let regions = inspect(&source).unwrap().regions;
        assert_eq!(
            regions
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            ["Outer.Inner.same", "Outer.same"]
        );
        assert_eq!(resolve(&source, "first").unwrap().name, "Outer.Inner.same");
        assert_eq!(resolve(&source, "Outer.same").unwrap().marker, "second");
        let error = resolve(&source, "same").unwrap_err().to_string();
        assert!(
            error.contains("ambiguous")
                && error.contains("Outer.Inner.same")
                && error.contains("Outer.same")
        );
    }

    #[test]
    fn shared_markers_are_distinguished_by_their_theorem_namespace() {
        let source = format!(
            "namespace Left\n{}end Left\nnamespace Right\n{}end Right\n",
            theorem("identity", "identity"),
            theorem("identity", "identity")
        );
        let left = resolve(&source, "Left.identity").unwrap();
        let right = resolve(&source, "Right.identity").unwrap();
        assert_ne!(left.content, right.content);
        assert!(source[left.content].contains("sorry"));
        assert!(source[right.content].contains("sorry"));
        assert!(resolve(&source, "identity")
            .unwrap_err()
            .to_string()
            .contains("ambiguous"));
    }

    #[test]
    fn canonical_names_take_precedence_over_marker_aliases() {
        let source = format!(
            "{}namespace Nested\n{}end Nested\n",
            theorem("identity", "root"),
            theorem("other", "identity")
        );
        assert_eq!(resolve(&source, "identity").unwrap().marker, "root");
        assert_eq!(resolve(&source, "Nested.other").unwrap().marker, "identity");
    }

    #[test]
    fn dotted_namespace_components_and_absolute_names_remain_complete() {
        let source = format!("namespace Outer.Inner\n{}namespace _root_.Other.«Dotted.name»\n{}end _root_.Other.«Dotted.name»\nend Outer.Inner\n", theorem("identity", "first"), theorem("identity", "second"));
        let names = inspect(&source)
            .unwrap()
            .regions
            .into_iter()
            .map(|region| region.name)
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            ["Outer.Inner.identity", "Other.«Dotted.name».identity"]
        );
    }

    #[test]
    fn root_names_attributes_unicode_and_crlf_keep_the_exact_region() {
        let source = format!(
            "namespace Outer\n@[simp]\n{}end Outer\n",
            theorem("_root_.identity'", "legacy")
        )
        .replace('\n', "\r\n");
        let region = resolve(&source, "identity'").unwrap();
        assert_eq!(region.name, "identity'");
        assert_eq!(&source[region.content], "  sorry\r\n");
        let unicode = theorem("«恒等»", "unicode-marker");
        assert_eq!(resolve(&unicode, "«恒等»").unwrap().name, "«恒等»");
    }

    #[test]
    fn discovery_does_not_confuse_unmarked_theorems_with_an_empty_scope() {
        let unmarked = inspect("theorem untouched : True := by trivial\n").unwrap();
        assert_eq!(unmarked.theorems, 1);
        assert!(unmarked.regions.is_empty());
        let empty = inspect("def value : Nat := 3\n").unwrap();
        assert_eq!(empty.theorems, 0);
        assert!(inspect("theorem broken : :=\n").is_err());
    }

    #[test]
    fn context_keeps_marker_text_in_strings_and_block_comments() {
        let source = format!("/-\n-- fr:proof-begin fake\nfixed context\n-- fr:proof-end fake\n-/\ndef label := \"-- fr:proof-begin text\"\n{}", theorem("identity", "identity"));
        let context = without_proofs(&source).unwrap();
        assert_eq!(inspect(&source).unwrap().regions.len(), 1);
        assert!(context.contains("fixed context"));
        assert!(context.contains("def label"));
        assert!(!context.contains("sorry"));
        assert_eq!(
            without_proofs(&source.replace("sorry", "rfl")).unwrap(),
            context
        );
        for literal in [
            "def label := \"\n-- fr:proof-begin fake\nfixed text\n-- fr:proof-end fake\n\"\n",
            "def «\n-- fr:proof-begin fake\nfixed name\n-- fr:proof-end fake\n» := 1\n",
            "def quoted := `(\n-- fr:proof-begin fake\nTrue\n-- fr:proof-end fake\n)\n",
        ] {
            let source = format!("{literal}{}", theorem("identity", "identity"));
            assert_eq!(inspect(&source).unwrap().regions.len(), 1);
            assert!(without_proofs(&source).unwrap().starts_with(literal));
        }
    }

    #[test]
    fn misplaced_nested_and_duplicate_regions_refuse_without_retargeting() {
        let valid = theorem("identity", "identity");
        for source in [
            valid.replace("theorem", "def"),
            valid.replace("-- fr:proof-end identity", "-- fr:proof-end other"),
            valid.replace("  sorry", "  -- fr:proof-begin nested\n  sorry"),
            valid.replace(
                "  sorry",
                "  trivial\n  -- fr:proof-end identity\n  skip\n  -- fr:proof-begin identity",
            ),
            valid.replace(
                "  sorry",
                "  exact helper\nwhere\n  helper : True := True.intro",
            ),
            format!("{valid}{valid}"),
            "-- fr:proof-begin outside\nsorry\n-- fr:proof-end outside\n".into(),
        ] {
            assert!(inspect(&source).is_err(), "{source}");
        }
    }
}
