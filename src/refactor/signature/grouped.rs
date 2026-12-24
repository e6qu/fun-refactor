use super::Change;
use crate::span::Span;
use tree_sitter::Node;

pub(super) struct Named {
    pub(super) name: Span,
    text: String,
}

pub(super) fn named(list: Node<'_>, source: &str) -> Option<Vec<Named>> {
    let mut found = Vec::new();
    let mut shared = false;
    let mut cursor = list.walk();
    for child in list.named_children(&mut cursor) {
        if child.kind() != "parameter_declaration" {
            return None;
        }
        let kind = child.child_by_field_name("type")?;
        let mut inner = child.walk();
        let names: Vec<Node<'_>> = child.children_by_field_name("name", &mut inner).collect();
        if names.is_empty() {
            return None;
        }
        shared |= names.len() > 1;
        for name in names {
            let text = format!(
                "{} {}",
                &source[name.byte_range()],
                &source[kind.byte_range()]
            );
            found.push(Named {
                name: Span::from(name),
                text,
            });
        }
    }
    shared.then_some(found)
}

pub(super) fn rewritten(parameters: &[Named], change: &Change) -> Option<String> {
    let mut texts: Vec<String> = parameters.iter().map(|p| p.text.clone()).collect();
    match change {
        Change::Remove(at) if *at < texts.len() => {
            texts.remove(*at);
        }
        Change::Move { from, to } if *from < texts.len() && *to < texts.len() => {
            let moved = texts.remove(*from);
            texts.insert(*to, moved);
        }
        Change::Add {
            at, declaration, ..
        } if *at <= texts.len() => texts.insert(*at, declaration.clone()),
        _ => return None,
    }
    Some(format!("({})", texts.join(", ")))
}
