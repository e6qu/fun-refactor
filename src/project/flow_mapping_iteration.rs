use super::*;
use lists::{Element, Facts, List, References};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Active,
    Exhausted,
    Resized,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Explicit {
    iteration: Iteration,
    state: State,
}

impl Explicit {
    pub(super) fn make_uncertain(&mut self) -> bool {
        !std::mem::replace(&mut self.iteration.uncertain, true)
    }
}

enum Step {
    Item(Element),
    End,
    Resized,
    Unchecked,
}

fn object_refs(object: String) -> References {
    References {
        ids: BTreeSet::from([object]),
        scalar: false,
    }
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

    fn mapping_step(
        &mut self,
        node: Node<'t>,
        view: &View,
        iteration: &Iteration,
        env: &Environment,
    ) -> Step {
        let Some((_, mapping)) = self.exact_mapping(&object_refs(iteration.object.clone()), env)
        else {
            return Step::Unchecked;
        };
        if mapping.items.len() != iteration.keys.len() {
            return Step::Resized;
        }
        if mapping.revision != iteration.revision || mapping.revision == usize::MAX {
            self.cutoff("dictionary-iteration-keys-changed");
            return Step::Unchecked;
        }
        let Some(key) = iteration.keys.get(iteration.cursor) else {
            return Step::End;
        };
        Step::Item(self.view_item(
            node,
            view,
            key,
            mapping.items[iteration.cursor].clone(),
            env,
        ))
    }

    pub(super) fn explicit_mapping_iteration(
        &mut self,
        node: Node<'t>,
        callee: &str,
        args: &calls::Arguments,
        env: &Environment,
    ) -> Flow {
        let start = callee == "builtins.iter";
        if !self.solver.enabled || !args.checked {
            self.cutoff("dictionary-iterator-unchecked");
            return Flow::new();
        }
        if args.names.iter().any(Option::is_some) || !(1..=2).contains(&args.elements.len()) {
            self.sequence_error(node, env, "TypeError");
            return Flow::new();
        }
        if start && args.elements.len() == 2 {
            self.cutoff("dictionary-iterator-unchecked");
            self.normal = false;
            return Flow::new();
        }
        let refs = &args.elements[0].references;
        let existing = refs
            .ids
            .first()
            .filter(|_| !refs.scalar && refs.ids.len() == 1)
            .and_then(|id| {
                let heap = env.lists.borrow();
                Some((id, heap.objects.get(id)?.iterator.clone()?))
            });
        if start {
            if let Some((_, iterator)) = existing {
                if iterator.iteration.uncertain {
                    self.cutoff("dictionary-iterator-unchecked");
                    self.normal = false;
                } else {
                    self.record_list_references(node, env, refs.clone());
                }
            } else if let Some(view) = self.mapping_view(refs, env) {
                let Some((object, mapping)) =
                    self.exact_mapping(&object_refs(view.mapping.clone()), env)
                else {
                    self.normal = false;
                    return Flow::new();
                };
                let value = List {
                    items: Vec::new(),
                    minimum: 0,
                    tuple: false,
                    keys: None,
                    view: None,
                    iterator: Some(Explicit {
                        iteration: Iteration {
                            view: Some(view),
                            object,
                            keys: mapping.keys.unwrap_or_default(),
                            revision: mapping.revision,
                            epoch: 0,
                            cursor: 0,
                            uncertain: false,
                        },
                        state: State::Active,
                    }),
                    revision: 0,
                    // This heap object is not a sequence.
                    uncertain_shape: true,
                };
                if self.allocate_object(node, value, env).is_none() {
                    self.normal = false;
                }
            } else if args.elements[0].facts.noniterable {
                self.sequence_error(node, env, "TypeError");
            } else {
                self.cutoff("dictionary-iterator-unchecked");
                self.normal = false;
            }
            return Flow::new();
        }
        let Some((id, mut iterator)) = existing else {
            if args.elements[0].facts.noniterable {
                self.sequence_error(node, env, "TypeError");
            } else {
                self.cutoff("dictionary-iterator-unchecked");
                self.normal = false;
            }
            return Flow::new();
        };
        let step = if iterator.iteration.uncertain {
            self.cutoff("dictionary-iterator-unchecked");
            Step::Unchecked
        } else {
            match iterator.state {
                State::Active => self.mapping_step(
                    node,
                    iterator.iteration.view.as_ref().unwrap(),
                    &iterator.iteration,
                    env,
                ),
                State::Exhausted => Step::End,
                State::Resized => Step::Resized,
            }
        };
        match step {
            Step::Item(_) => iterator.iteration.cursor += 1,
            Step::End => iterator.state = State::Exhausted,
            Step::Resized => iterator.state = State::Resized,
            Step::Unchecked => {
                self.normal = false;
                return Flow::new();
            }
        }
        // Save the cursor or terminal state before recording any exceptional exit.
        env.lists.borrow_mut().objects.get_mut(id).unwrap().iterator = Some(iterator);
        let value = match step {
            Step::Item(value) => value,
            Step::End if args.elements.len() == 2 => args.elements[1].clone(),
            Step::End => {
                self.sequence_error(node, env, "StopIteration");
                return Flow::new();
            }
            Step::Resized => {
                self.sequence_error(node, env, "RuntimeError");
                return Flow::new();
            }
            Step::Unchecked => unreachable!(),
        };
        self.record_list_references(node, env, value.references.clone());
        env.lists
            .borrow_mut()
            .expression_facts
            .insert((self.file.to_owned(), node.start_byte()), value.facts.clone());
        self.extend(self.element_flow(&value, env), node, "dictionary-next")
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
        let refs = object_refs(iteration.object.clone());
        if iteration.uncertain {
            self.cutoff("dictionary-iteration-unchecked");
            self.normal = false;
            return false;
        }
        let value = if let Some(view) = &iteration.view {
            match self.mapping_step(node, view, &iteration, env) {
                Step::Item(value) => value,
                Step::End => return false,
                Step::Resized => {
                    self.sequence_error(node, env, "RuntimeError");
                    return false;
                }
                Step::Unchecked => {
                    self.normal = false;
                    return false;
                }
            }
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
