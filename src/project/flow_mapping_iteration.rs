use super::*;
use lists::{Element, Facts, References};
use mappings::{Key, View, ViewKind};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Iteration {
    view: Option<View>,
    object: String,
    keys: Vec<Key>,
    revision: usize,
    epoch: usize,
    cursor: usize,
    uncertain: bool,
}

pub(super) fn context(env: &Environment) -> Vec<(usize, usize, usize)> {
    env.iterations
        .iter()
        .map(|(site, value)| (*site, value.epoch, value.cursor))
        .collect()
}

pub(super) fn join(into: &mut Environment, from: &Environment) -> bool {
    let mut changed = false;
    for (site, other) in &from.iterations {
        if let Some(value) = into.iterations.get_mut(site) {
            if value != other && !value.uncertain {
                value.uncertain = true;
                changed = true;
            }
        }
    }
    changed
}

impl<'a, 'p, 't> Analyzer<'a, 'p, 't> {
    pub(super) fn mapping_view(&self, refs: &References, env: &Environment) -> Option<View> {
        if refs.scalar || refs.ids.len() != 1 {
            return None;
        }
        let id = refs.ids.first()?;
        let heap = env.lists.borrow();
        let value = heap.objects.get(id)?;
        if value.uncertain_shape {
            return None;
        }
        value.view.clone().or_else(|| {
            value.keys.as_ref().map(|_| View {
                mapping: id.clone(),
                kind: ViewKind::Keys,
            })
        })
    }

    fn key_element(&mut self, node: Node<'t>, key: &Key, env: &Environment) -> Element {
        if let Key::Tuple(keys) = key {
            let mut items = Vec::new();
            for (index, key) in keys.iter().enumerate() {
                self.list_sites.push(format!("key-{index}"));
                items.push(self.key_element(node, key, env));
                self.list_sites.pop();
            }
            let flow = self.allocate_sequence(node, items, env, true);
            self.list_element(node, flow, env)
        } else {
            Element {
                facts: Facts {
                    key: Some(key.clone()),
                    plain_string: matches!(key, Key::Text(_)),
                    noniterable: !matches!(key, Key::Text(_)),
                },
                ..Element::default()
            }
        }
    }

    pub(super) fn allocate_mapping_pair(
        &mut self,
        node: Node<'t>,
        key: &Key,
        value: Element,
        env: &Environment,
    ) -> Flow {
        self.list_sites.push("item-key".into());
        let key = self.key_element(node, key, env);
        self.list_sites.pop();
        self.allocate_sequence(node, vec![key, value], env, true)
    }

    fn view_item(
        &mut self,
        node: Node<'t>,
        view: &View,
        key: &Key,
        value: Element,
        env: &Environment,
    ) -> Element {
        match view.kind {
            ViewKind::Values => value,
            ViewKind::Keys => self.key_element(node, key, env),
            ViewKind::Items => {
                let flow = self.allocate_mapping_pair(node, key, value, env);
                self.list_element(node, flow, env)
            }
        }
    }

    pub(super) fn mapping_items(
        &mut self,
        node: Node<'t>,
        view: &View,
        env: &Environment,
    ) -> Option<Vec<Element>> {
        let refs = References {
            ids: BTreeSet::from([view.mapping.clone()]),
            scalar: false,
        };
        let (_, mapping) = self.exact_mapping(&refs, env)?;
        let mut items = Vec::new();
        for (index, (key, value)) in mapping.keys.unwrap().iter().zip(mapping.items).enumerate() {
            self.list_sites.push(format!("view-item-{index}"));
            items.push(self.view_item(node, view, key, value, env));
            self.list_sites.pop();
        }
        Some(items)
    }

    pub(super) fn start_mapping_iteration(&mut self, node: Node<'t>, env: &mut Environment) {
        if !self.solver.enabled
            || node
                .children(&mut node.walk())
                .any(|child| child.kind() == "async")
        {
            self.cutoff("dictionary-iteration-unchecked");
            self.normal = false;
            return;
        }
        let Some(right) = node.child_by_field_name("right") else {
            self.cutoff("dictionary-iteration-unchecked");
            return;
        };
        let flow = self.expression(right, env);
        if !self.normal {
            return;
        }
        let value = self.list_element(right, flow, env);
        if value.references.ids.is_empty() && value.facts.noniterable {
            self.sequence_error(node, env, "TypeError");
            return;
        }
        let view = self.mapping_view(&value.references, env);
        let source = if let Some(view) = &view {
            self.exact_mapping(
                &References {
                    ids: BTreeSet::from([view.mapping.clone()]),
                    scalar: false,
                },
                env,
            )
        } else {
            self.exact_list(&value.references, env)
                .map(|list| (value.references.ids.first().unwrap().clone(), list))
        };
        let Some((object, collection)) = source else {
            self.cutoff("dictionary-iteration-unchecked");
            self.normal = false;
            return;
        };
        let epoch = env
            .iterations
            .get(&node.start_byte())
            .map_or(0, |prior| prior.epoch + 1);
        env.iterations.insert(
            node.start_byte(),
            Iteration {
                view,
                object,
                keys: collection.keys.unwrap_or_default(),
                revision: collection.revision,
                epoch,
                cursor: 0,
                uncertain: false,
            },
        );
    }

    pub(super) fn next_mapping_iteration(&mut self, node: Node<'t>, env: &mut Environment) -> bool {
        let Some(iteration) = env.iterations.get(&node.start_byte()).cloned() else {
            self.cutoff("dictionary-iteration-unchecked");
            self.normal = false;
            return false;
        };
        let refs = References {
            ids: BTreeSet::from([iteration.object.clone()]),
            scalar: false,
        };
        if iteration.uncertain {
            self.cutoff("dictionary-iteration-unchecked");
            self.normal = false;
            return false;
        }
        let value = if let Some(view) = &iteration.view {
            let Some((_, mapping)) = self.exact_mapping(&refs, env) else {
                self.normal = false;
                return false;
            };
            if mapping.items.len() != iteration.keys.len() {
                self.sequence_error(node, env, "RuntimeError");
                return false;
            }
            if mapping.revision != iteration.revision || mapping.revision == usize::MAX {
                self.cutoff("dictionary-iteration-keys-changed");
                self.normal = false;
                return false;
            }
            if iteration.cursor == iteration.keys.len() {
                return false;
            }
            self.view_item(
                node,
                view,
                &iteration.keys[iteration.cursor],
                mapping.items[iteration.cursor].clone(),
                env,
            )
        } else {
            let Some(sequence) = self.exact_list(&refs, env) else {
                self.normal = false;
                return false;
            };
            let Some(value) = sequence.items.get(iteration.cursor) else {
                return false;
            };
            value.clone()
        };
        env.iterations.get_mut(&node.start_byte()).unwrap().cursor += 1;
        let Some(target) = node.child_by_field_name("left") else {
            self.cutoff("dictionary-iteration-target");
            return false;
        };
        if assignments::target_names(target).is_none() {
            self.cutoff("dictionary-iteration-target");
            self.normal = false;
            return false;
        }
        self.unpack_target(target, &value, env, 0, &mut 128);
        if !self.normal {
            self.raised_assignment = Some(env.clone());
        }
        true
    }
}
