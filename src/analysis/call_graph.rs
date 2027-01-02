//! Call graph construction over the resolved index.

use crate::index::Index;
use crate::lang::Language;
use crate::model::{Confidence, Reference, ReferenceKind, Symbol, SymbolId, SymbolKind};
use crate::parse::Parsers;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

#[cfg(any(feature = "cli", feature = "wasm"))]
mod implied;
mod report;

/// A call edge between two functions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallEdge {
    /// Byte offset of the call site.
    pub offset: usize,
    pub file: PathBuf,
    pub confidence: Confidence,
    /// Whether a resolved reference produced this edge or hierarchy analysis did.
    pub origin: EdgeOrigin,
}

/// Where a call edge came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeOrigin {
    /// A reference the index resolved to this definition.
    Resolved,
    /// Class hierarchy analysis: the call site could not name one definition, and
    /// this is one of the implementations the workspace's own declarations admit.
    Hierarchy(HierarchyBasis),
    /// A function assigned to the name the call goes through: `Held { run: candidate }` and,
    /// elsewhere, `(h.run)()`.
    FunctionValue,
    FunctionReference,
    Implied,
}

impl EdgeOrigin {
    pub fn as_str(&self) -> &'static str {
        match self {
            EdgeOrigin::Resolved => "resolved",
            EdgeOrigin::Hierarchy(basis) => basis.as_str(),
            EdgeOrigin::FunctionValue => "function-value",
            EdgeOrigin::FunctionReference => "function-reference",
            EdgeOrigin::Implied => "implied",
        }
    }

    pub fn is_hierarchy(&self) -> bool {
        matches!(self, EdgeOrigin::Hierarchy(_))
    }

    /// Whether the program picks this callee while it runs.
    pub fn is_dispatch(&self) -> bool {
        !matches!(self, EdgeOrigin::Resolved)
    }
}

/// What licensed a hierarchy edge, strongest evidence first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HierarchyBasis {
    /// The receiver's type is settled, by an annotation or by the inference behind `held_by`,
    /// and it names this owner.
    ReceiverType,
    /// Rust: an `impl Trait for Type` block names the trait outright.
    ImplementedTrait,
    /// Go: the type's method set covers the interface's.
    InterfaceMethodSet,
    /// A declared supertype: TypeScript `implements` / `extends`, Python
    /// `class C(Base)`.
    DeclaredSupertype,
    /// No declared relationship: the receiver's type is unknown and only the method name
    /// matched.
    MethodName,
}

impl HierarchyBasis {
    pub fn as_str(&self) -> &'static str {
        match self {
            HierarchyBasis::ReceiverType => "receiver-type",
            HierarchyBasis::ImplementedTrait => "implemented-trait",
            HierarchyBasis::InterfaceMethodSet => "interface-method-set",
            HierarchyBasis::DeclaredSupertype => "declared-supertype",
            HierarchyBasis::MethodName => "method-name",
        }
    }
}

/// A directed graph of callables.
#[derive(Debug, Default)]
pub struct CallGraph {
    graph: DiGraph<SymbolId, CallEdge>,
    nodes: HashMap<SymbolId, NodeIndex>,
    /// Call sites whose callee did not resolve, kept for the report.
    pub unresolved: Vec<UnresolvedCall>,
    /// Resolved calls written outside any function, so no node can hold the caller.
    pub file_scope: Vec<FileScopeCall>,
    /// Files whose hierarchy failed to read or parse.
    pub hierarchy_gaps: Vec<(PathBuf, String)>,
}

#[cfg(feature = "cli")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CallGraphSnapshot {
    nodes: Vec<SymbolId>,
    edges: Vec<(SymbolId, SymbolId, CallEdge)>,
    unresolved: Vec<UnresolvedCall>,
    file_scope: Vec<FileScopeCall>,
    hierarchy_gaps: Vec<(PathBuf, String)>,
}

/// A call written at file scope, whose callee the index did resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileScopeCall {
    pub callee: SymbolId,
    pub callee_name: String,
    pub file: PathBuf,
    pub offset: usize,
    pub confidence: Confidence,
}

/// A call site we could see but not resolve to a definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnresolvedCall {
    pub caller: Option<SymbolId>,
    pub callee_name: String,
    pub file: PathBuf,
    pub offset: usize,
    pub confidence: Confidence,
}

/// Which direction to walk the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction2 {
    /// Who calls this?
    Callers,
    /// What does this call?
    Callees,
}

/// A bounded piece of the call graph, ready to be drawn.
#[derive(Debug, Clone)]
pub struct Neighbourhood {
    pub start: SymbolId,
    /// Every function reached, with its distance.
    pub nodes: Vec<(SymbolId, i32)>,
    /// From, to, and whether the edge is a dispatch candidate.
    pub edges: Vec<(SymbolId, SymbolId, bool)>,
    pub more: bool,
}

impl CallGraph {
    /// Build a call graph from a resolved index.
    pub fn build(index: &Index) -> Self {
        let hierarchy = Hierarchy::scanned(index);
        Self::build_with(index, &hierarchy)
    }

    #[cfg(feature = "cli")]
    pub fn build_cached(index: &Index, cache: &crate::cache::Cache) -> Self {
        crate::capabilities::record_workspace(crate::capabilities::Capability::CallGraph, index);
        if let Some(key) = index.workspace_cache_key("call-graph-v3") {
            if let Some(snapshot) = cache.get_analysis::<CallGraphSnapshot>(&key) {
                if let Some(graph) = Self::from_snapshot(index, snapshot) {
                    return graph;
                }
            }
            let graph = Self::build(index);
            cache.put_analysis(&key, &graph.snapshot());
            return graph;
        }
        Self::build(index)
    }

    /// [`CallGraph::build`], answered once per index.
    pub fn built(index: &Index) -> std::rc::Rc<Self> {
        thread_local! {
            static GRAPHS: std::cell::RefCell<HashMap<u64, std::rc::Rc<CallGraph>>> =
                std::cell::RefCell::new(HashMap::new());
        }
        GRAPHS.with(|cache| {
            if let Some(hit) = cache.borrow().get(&index.generation) {
                return hit.clone();
            }
            let graph = std::rc::Rc::new(Self::build(index));
            let mut cache = cache.borrow_mut();
            if cache.len() >= 16 {
                cache.clear();
            }
            cache.insert(index.generation, graph.clone());
            graph
        })
    }

    #[cfg(feature = "cli")]
    fn snapshot(&self) -> CallGraphSnapshot {
        let mut nodes = self.nodes.keys().copied().collect::<Vec<_>>();
        nodes.sort();
        let mut edges = self
            .edges()
            .into_iter()
            .map(|(from, to, edge)| (from, to, edge.clone()))
            .collect::<Vec<_>>();
        edges.sort_by_key(|(from, to, edge)| (*from, *to, edge.offset));
        CallGraphSnapshot {
            nodes,
            edges,
            unresolved: self.unresolved.clone(),
            file_scope: self.file_scope.clone(),
            hierarchy_gaps: self.hierarchy_gaps.clone(),
        }
    }

    #[cfg(feature = "cli")]
    fn from_snapshot(index: &Index, snapshot: CallGraphSnapshot) -> Option<Self> {
        if snapshot.nodes.iter().any(|id| {
            !index
                .symbol(*id)
                .is_some_and(|symbol| symbol.kind.is_callable())
        }) || snapshot
            .edges
            .iter()
            .any(|(from, to, _)| !snapshot.nodes.contains(from) || !snapshot.nodes.contains(to))
        {
            return None;
        }
        let mut graph = CallGraph {
            unresolved: snapshot.unresolved,
            file_scope: snapshot.file_scope,
            hierarchy_gaps: snapshot.hierarchy_gaps,
            ..CallGraph::default()
        };
        for id in snapshot.nodes {
            graph.node_for(id);
        }
        for (from, to, edge) in snapshot.edges {
            let from = graph.node_for(from);
            let to = graph.node_for(to);
            graph.graph.add_edge(from, to, edge);
        }
        Some(graph)
    }

    /// Build against a hierarchy an earlier scan produced.
    pub fn build_with(index: &Index, hierarchy: &Hierarchy) -> Self {
        crate::capabilities::record_workspace(crate::capabilities::Capability::CallGraph, index);
        let mut cg = CallGraph {
            hierarchy_gaps: hierarchy.gaps.clone(),
            ..CallGraph::default()
        };

        // Every callable becomes a node, so a function with no edges still appears.
        for symbol in &index.symbols {
            if symbol.kind.is_callable() {
                cg.node_for(symbol.id);
            }
        }

        let mut seen_sites: HashSet<(PathBuf, usize)> = HashSet::new();
        let mut edges: HashSet<(SymbolId, SymbolId, usize)> = HashSet::new();

        for reference in &index.references {
            if reference.kind != ReferenceKind::Call {
                continue;
            }
            let caller = enclosing_callable(index, &reference.file, reference.span.start);
            seen_sites.insert((reference.file.clone(), reference.span.start));

            match reference.target.and_then(|t| index.symbol(t)) {
                Some(callee) if callee.kind.is_callable() => {
                    let Some(caller_id) = caller else {
                        cg.file_scope.push(FileScopeCall {
                            callee: callee.id,
                            callee_name: reference.name.clone(),
                            file: reference.file.clone(),
                            offset: reference.span.start,
                            confidence: reference.confidence,
                        });
                        continue;
                    };
                    edges.insert((caller_id, callee.id, reference.span.start));
                    let from = cg.node_for(caller_id);
                    let to = cg.node_for(callee.id);
                    cg.graph.add_edge(
                        from,
                        to,
                        CallEdge {
                            offset: reference.span.start,
                            file: reference.file.clone(),
                            confidence: reference.confidence,
                            origin: EdgeOrigin::Resolved,
                        },
                    );
                    // Resolving is not the same as arriving.
                    let implementations = hierarchy.implementations_of(index, callee.id);
                    // The same narrowing as the dispatch layer below.
                    let kin = match implementations.is_empty() {
                        true => None,
                        false => Family::of(callee.language).and_then(|family| {
                            crate::refactor::receiver_known_type(index, reference)
                                .filter(|ty| hierarchy.knows(family, ty))
                                .map(|ty| hierarchy.kin_of(family, &ty))
                        }),
                    };
                    for implementation in implementations {
                        if let Some(kin) = &kin {
                            let owner = index
                                .symbol(implementation)
                                .and_then(|s| s.qualifier.as_deref());
                            if !owner.is_some_and(|q| kin.contains(q)) {
                                continue;
                            }
                        }
                        if !edges.insert((caller_id, implementation, reference.span.start)) {
                            continue;
                        }
                        let target = cg.node_for(implementation);
                        cg.graph.add_edge(
                            from,
                            target,
                            CallEdge {
                                offset: reference.span.start,
                                file: reference.file.clone(),
                                confidence: Confidence::FieldBased,
                                origin: EdgeOrigin::Hierarchy(basis_for(callee.language)),
                            },
                        );
                    }
                }
                _ => {
                    cg.unresolved.push(UnresolvedCall {
                        caller,
                        callee_name: reference.name.clone(),
                        file: reference.file.clone(),
                        offset: reference.span.start,
                        confidence: reference.confidence,
                    });
                }
            }
        }

        cg.add_function_value_edges(index, hierarchy, &mut edges);
        cg.add_function_reference_edges(index, &mut edges);
        cg.add_implied_edges(index, hierarchy, &mut edges);
        cg.add_property_edges(index, hierarchy, &mut edges);
        cg.add_dispatch_edges(index, hierarchy, &mut seen_sites, &mut edges);
        cg
    }

    fn add_function_reference_edges(
        &mut self,
        index: &Index,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        for (reference, callee) in function_references(index) {
            let at = reference.span.start;
            let Some(caller) = enclosing_callable(index, &reference.file, at) else {
                continue;
            };
            if !edges.insert((caller, callee, at)) {
                continue;
            }
            let (from, to) = (self.node_for(caller), self.node_for(callee));
            self.graph.add_edge(
                from,
                to,
                CallEdge {
                    offset: at,
                    file: reference.file.clone(),
                    confidence: reference.confidence,
                    origin: EdgeOrigin::FunctionReference,
                },
            );
        }
    }

    /// Follow a call that goes through a name to the functions put behind that name.
    fn add_function_value_edges(
        &mut self,
        index: &Index,
        hierarchy: &Hierarchy,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        let bound = hierarchy.function_values.is_empty() && hierarchy.passed.is_empty();
        if bound && hierarchy.function_returns.is_empty() {
            return;
        }

        let mut values: BTreeMap<FunctionValueSlot, BTreeSet<SymbolId>> = BTreeMap::new();
        let mut aliases: Vec<(FunctionValueSlot, FunctionValueSlot)> = Vec::new();
        for (path, bindings) in &hierarchy.function_values {
            for binding in bindings {
                let bound = function_value_slots(
                    index,
                    path,
                    binding.name_offset,
                    &binding.name,
                    binding.owner.as_deref(),
                    binding.owner.is_some(),
                );
                if bound.is_empty() {
                    continue;
                }
                let direct = index
                    .definition_at(path, binding.value_offset)
                    .filter(|symbol| symbol.kind.is_callable())
                    .map(|symbol| symbol.id);
                if let Some(callee) = direct {
                    for bound in bound {
                        values.entry(bound).or_default().insert(callee);
                    }
                } else if let Some(source) =
                    function_value_slots(index, path, binding.value_offset, "", None, false)
                        .into_iter()
                        .next()
                {
                    aliases.extend(bound.into_iter().map(|bound| (bound, source.clone())));
                }
            }
        }
        let mut owned: HashMap<PathBuf, HashMap<SymbolId, Vec<SymbolId>>> = HashMap::new();
        for (path, passed) in &hierarchy.passed {
            let places = implied::Places::of(index, path);
            for passed in passed {
                let callee = places.at(index, passed.callee_offset);
                let Some(function) = callee.filter(|symbol| symbol.kind.is_callable()) else {
                    continue;
                };
                let parameters = owned
                    .entry(function.file.clone())
                    .or_insert_with(|| implied::parameters(index, &function.file));
                let parameter = parameters
                    .get(&function.id)
                    .and_then(|named| named.get(passed.position));
                let Some(parameter) = parameter else {
                    continue;
                };
                let bound = FunctionValueSlot::Symbol(*parameter);
                match places.at(index, passed.value_offset) {
                    Some(value) if value.kind.is_callable() => {
                        values.entry(bound).or_default().insert(value.id);
                    }
                    Some(value) => aliases.push((bound, FunctionValueSlot::Symbol(value.id))),
                    None => {}
                }
            }
        }
        let mut changed = true;
        while changed {
            changed = false;
            for (bound, source) in &aliases {
                let Some(callees) = values.get(source).cloned() else {
                    continue;
                };
                let here = values.entry(bound.clone()).or_default();
                let before = here.len();
                here.extend(callees);
                changed |= here.len() != before;
            }
        }
        let mut returns: BTreeMap<SymbolId, BTreeSet<SymbolId>> = BTreeMap::new();
        for (path, returned) in &hierarchy.function_returns {
            for returned in returned {
                let Some(factory) = enclosing_callable(index, path, returned.value_offset) else {
                    continue;
                };
                let direct = index
                    .definition_at(path, returned.value_offset)
                    .filter(|symbol| symbol.kind.is_callable())
                    .map(|symbol| symbol.id);
                let callees = match direct {
                    Some(callee) => Some(BTreeSet::from([callee])),
                    None => {
                        function_value_slots(index, path, returned.value_offset, "", None, false)
                            .into_iter()
                            .find_map(|slot| values.get(&slot).cloned())
                    }
                };
                if let Some(callees) = callees {
                    returns.entry(factory).or_default().extend(callees);
                }
            }
        }

        let mut wrappers: HashMap<SymbolId, BTreeSet<SymbolId>> = HashMap::new();
        for (path, wrapped) in &hierarchy.wrapped {
            for wrapped in wrapped {
                let function = index.definition_at(path, wrapped.name_offset);
                let made = index
                    .definition_at(path, wrapped.wrapper_offset)
                    .and_then(|wrapper| returns.get(&wrapper.id));
                if let (Some(function), Some(made)) = (function, made) {
                    wrappers.entry(function.id).or_default().extend(made);
                }
            }
        }
        let calls = index
            .references
            .iter()
            .filter(|reference| !wrappers.is_empty() && reference.kind == ReferenceKind::Call);
        for reference in calls {
            let at = reference.span.start;
            let made = reference.target.and_then(|target| wrappers.get(&target));
            let caller = enclosing_callable(index, &reference.file, at);
            let (Some(made), Some(caller)) = (made, caller) else {
                continue;
            };
            for callee in made {
                if !edges.insert((caller, *callee, at)) {
                    continue;
                }
                let (from, to) = (self.node_for(caller), self.node_for(*callee));
                self.graph.add_edge(
                    from,
                    to,
                    CallEdge {
                        offset: at,
                        file: reference.file.clone(),
                        confidence: Confidence::FieldBased,
                        origin: EdgeOrigin::FunctionValue,
                    },
                );
            }
        }

        for (path, calls) in &hierarchy.calls {
            for call in calls {
                let reference = index.reference_at(path, call.offset);
                let resolved = reference
                    .and_then(|reference| reference.target)
                    .and_then(|id| index.symbol(id));
                let callees = if call.invokes_result {
                    resolved
                        .filter(|symbol| symbol.kind.is_callable())
                        .and_then(|symbol| returns.get(&symbol.id).cloned())
                } else {
                    if resolved.is_some_and(|symbol| symbol.kind.is_callable()) {
                        continue;
                    }
                    let owner = reference.and_then(|reference| {
                        crate::refactor::receiver_known_type(index, reference)
                    });
                    let field = reference.is_some_and(|reference| reference.receiver.is_some());
                    let candidates: BTreeSet<SymbolId> = function_value_slots(
                        index,
                        path,
                        call.offset,
                        &call.name,
                        owner.as_deref(),
                        field && owner.is_none(),
                    )
                    .into_iter()
                    .flat_map(|slot| values.get(&slot).into_iter().flatten().copied())
                    .collect();
                    (!candidates.is_empty()).then_some(candidates)
                };
                let Some(callees) = callees else {
                    continue;
                };
                let Some(caller_id) = enclosing_callable(index, path, call.offset) else {
                    continue;
                };
                for callee in callees {
                    if !edges.insert((caller_id, callee, call.offset)) {
                        continue;
                    }
                    let from = self.node_for(caller_id);
                    let to = self.node_for(callee);
                    self.graph.add_edge(
                        from,
                        to,
                        CallEdge {
                            offset: call.offset,
                            file: path.clone(),
                            confidence: Confidence::FieldBased,
                            origin: EdgeOrigin::FunctionValue,
                        },
                    );
                }
            }
        }
    }

    fn add_property_edges(
        &mut self,
        index: &Index,
        hierarchy: &Hierarchy,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        let mut accessors: HashMap<(PathBuf, Option<String>, String), Vec<SymbolId>> =
            HashMap::new();
        let mut properties: HashSet<SymbolId> = HashSet::new();
        for (path, offsets) in &hierarchy.properties {
            for offset in offsets {
                let Some(symbol) = index.definition_at(path, *offset) else {
                    continue;
                };
                properties.insert(symbol.id);
                let key = (path.clone(), symbol.qualifier.clone(), symbol.name.clone());
                accessors.entry(key).or_default().push(symbol.id);
            }
        }
        if properties.is_empty() {
            return;
        }
        let methods = methods_by_owner(index);
        let named: HashSet<&str> = properties
            .iter()
            .filter_map(|id| index.symbol(*id))
            .map(|symbol| symbol.name.as_str())
            .collect();
        for reference in &index.references {
            let read = reference.kind != ReferenceKind::Call;
            let named_here = read
                && named.contains(reference.name.as_str())
                && reference.language == Language::Python;
            let through_super = named_here && reference.receiver.as_deref() == Some("super()");
            let through_self = named_here
                && reference.receiver.as_deref() == Some("self")
                && !reference
                    .target
                    .is_some_and(|target| properties.contains(&target));
            if through_self || through_super {
                let caller = enclosing_callable(index, &reference.file, reference.span.start);
                let around = caller
                    .and_then(|caller| index.symbol(caller))
                    .and_then(|caller| caller.qualifier.clone());
                let owner = match through_super {
                    true => around,
                    false => crate::refactor::receiver_known_type(index, reference),
                };
                let (Some(owner), Some(caller)) = (owner, caller) else {
                    continue;
                };
                let family = Family::Python;
                let owners: BTreeSet<String> = match through_super {
                    true => hierarchy
                        .bases(family, &owner)
                        .iter()
                        .flat_map(|base| hierarchy.inherited(family, base, &reference.name))
                        .collect(),
                    false => {
                        let mut owners = hierarchy.inherited(family, &owner, &reference.name);
                        owners.extend(hierarchy.subtypes_of(family, &owner));
                        owners
                    }
                };
                let callees: Vec<SymbolId> = owners
                    .into_iter()
                    .filter_map(|owner| methods.get(&(family, owner, reference.name.clone())))
                    .flatten()
                    .copied()
                    .filter(|callee| properties.contains(callee))
                    .collect();
                for callee in callees {
                    self.add_property_edge(reference, caller, callee, edges);
                }
                continue;
            }
            let target = reference
                .target
                .filter(|target| read && properties.contains(target));
            let Some(property) = target.and_then(|target| index.symbol(target)) else {
                continue;
            };
            let at = reference.span.start;
            let Some(caller) = enclosing_callable(index, &reference.file, at) else {
                continue;
            };
            let key = (
                property.file.clone(),
                property.qualifier.clone(),
                property.name.clone(),
            );
            let mut callees: BTreeSet<SymbolId> =
                accessors.get(&key).into_iter().flatten().copied().collect();
            let below: Vec<SymbolId> = callees
                .iter()
                .flat_map(|callee| hierarchy.implementations_of(index, *callee))
                .collect();
            callees.extend(below);
            for callee in callees {
                self.add_property_edge(reference, caller, callee, edges);
            }
        }
    }

    fn add_property_edge(
        &mut self,
        reference: &Reference,
        caller: SymbolId,
        callee: SymbolId,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        let at = reference.span.start;
        if caller == callee || !edges.insert((caller, callee, at)) {
            return;
        }
        let (from, to) = (self.node_for(caller), self.node_for(callee));
        self.graph.add_edge(
            from,
            to,
            CallEdge {
                offset: at,
                file: reference.file.clone(),
                confidence: Confidence::FieldBased,
                origin: EdgeOrigin::Implied,
            },
        );
    }

    fn add_implied_edges(
        &mut self,
        index: &Index,
        hierarchy: &Hierarchy,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        if hierarchy.implied.is_empty() {
            return;
        }
        let owned = methods_by_owner(index);
        let methods: HashMap<(Family, &str, &str), &Vec<SymbolId>> = owned
            .iter()
            .map(|((family, owner, name), ids)| ((*family, owner.as_str(), name.as_str()), ids))
            .collect();
        for (path, implied) in &hierarchy.implied {
            let Some(family) = index.file(path).and_then(|info| Family::of(info.language)) else {
                continue;
            };
            let places = implied::Places::of(index, path);
            for call in implied {
                let named = call.owner_offset.and_then(|at| places.at(index, at));
                let class = named.filter(|symbol| symbol.kind == SymbolKind::Class);
                let capital = call.owner.starts_with(|first: char| first.is_uppercase());
                if call.owner_offset.is_some() && class.is_none() && !capital {
                    continue;
                }
                let owner = class.map_or(call.owner.as_str(), |class| class.name.as_str());
                let mut owners = match family {
                    Family::Python => hierarchy.inherited(family, owner, call.method),
                    _ => BTreeSet::new(),
                };
                if owners.is_empty() {
                    owners.insert(owner.to_string());
                }
                if call.below {
                    owners.extend(hierarchy.subtypes_of(family, owner));
                }
                let own = |callee: &SymbolId| match (class, index.symbol(*callee)) {
                    (Some(class), Some(found)) if found.qualifier.as_deref() == Some(owner) => {
                        found.file == class.file && class.full_span.contains(found.full_span)
                    }
                    _ => true,
                };
                let callees: Vec<SymbolId> = owners
                    .iter()
                    .filter_map(|owner| methods.get(&(family, owner.as_str(), call.method)))
                    .flat_map(|ids| ids.iter().copied())
                    .filter(own)
                    .collect();
                let caller = enclosing_callable(index, path, call.offset);
                for callee in callees {
                    let Some(caller) = caller else {
                        self.file_scope.push(FileScopeCall {
                            callee,
                            callee_name: call.method.to_string(),
                            file: path.clone(),
                            offset: call.offset,
                            confidence: Confidence::FieldBased,
                        });
                        continue;
                    };
                    if !edges.insert((caller, callee, call.offset)) {
                        continue;
                    }
                    let (from, to) = (self.node_for(caller), self.node_for(callee));
                    self.graph.add_edge(
                        from,
                        to,
                        CallEdge {
                            offset: call.offset,
                            file: path.clone(),
                            confidence: Confidence::FieldBased,
                            origin: EdgeOrigin::Implied,
                        },
                    );
                }
            }
        }
    }

    /// The hierarchy layer: fan a method call site out to every implementation the workspace's
    /// declarations admit.
    fn add_dispatch_edges(
        &mut self,
        index: &Index,
        hierarchy: &Hierarchy,
        seen_sites: &mut HashSet<(PathBuf, usize)>,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
    ) {
        let methods = methods_by_owner(index);
        // Dispatch targets depend only on the family and the method name, and a
        // workspace calls the same name from many places.
        let mut targets_for: HashMap<(Family, String), Vec<(String, HierarchyBasis)>> =
            HashMap::new();

        for (file, sites) in &hierarchy.call_sites {
            for site in sites {
                let reference = index.reference_at(file, site.offset);

                // The hierarchy scan reads the file itself.
                let Some(reference) = reference.filter(|r| r.name == site.name) else {
                    let gap = (
                        file.clone(),
                        format!(
                            "call site at byte {} names '{}', but the indexed source has no \
                             such reference there; this skipped the dispatch edges for it",
                            site.offset, site.name
                        ),
                    );
                    if !self.hierarchy_gaps.iter().any(|(path, _)| path == file) {
                        self.hierarchy_gaps.push(gap);
                    }
                    continue;
                };
                if index.receiver_is_outside(reference) {
                    continue;
                }
                let resolved = reference
                    .target
                    .and_then(|t| index.symbol(t))
                    .filter(|s| s.kind.is_callable());
                let caller = enclosing_callable(index, file, site.offset);

                // A site that resolved well enough to rewrite has one answer, and
                // fanning out from there would only inflate the graph.
                if resolved.is_some() && reference.confidence.is_safe_to_rewrite() {
                    self.add_resolved_site(
                        file, site, reference, resolved, caller, edges, seen_sites,
                    );
                    continue;
                }

                let targets = targets_for
                    .entry((site.family, site.name.clone()))
                    .or_insert_with(|| hierarchy.dispatch_targets(site.family, &site.name));

                // The receiver's settled type, where an annotation or the inference behind
                // `held_by` states one, keeps only its own kin as targets.
                let kin = crate::refactor::receiver_known_type(index, reference)
                    .filter(|ty| hierarchy.knows(site.family, ty))
                    .map(|ty| hierarchy.kin_of(site.family, &ty));

                let mut reached: Vec<(String, HierarchyBasis)> = targets
                    .iter()
                    .filter(|(owner, _)| kin.as_ref().is_none_or(|kin| kin.contains(owner)))
                    .cloned()
                    .collect();
                for owner in kin.iter().flatten() {
                    if !reached.iter().any(|(known, _)| known == owner) {
                        reached.push((owner.clone(), HierarchyBasis::ReceiverType));
                    }
                }
                let mut candidates = 0usize;
                for (owner, basis) in reached.iter() {
                    // A name-only match that survives the receiver's type is not a
                    // name-only match any more: the receiver itself licenses it.
                    let basis = match (&kin, basis) {
                        (Some(_), HierarchyBasis::MethodName) => HierarchyBasis::ReceiverType,
                        _ => *basis,
                    };
                    let key = (site.family, owner.clone(), site.name.clone());
                    let Some(implementations) = methods.get(&key) else {
                        continue;
                    };
                    for callee in implementations {
                        candidates += 1;
                        let Some(caller_id) = caller else { continue };
                        if !edges.insert((caller_id, *callee, site.offset)) {
                            continue;
                        }
                        let from = self.node_for(caller_id);
                        let to = self.node_for(*callee);
                        self.graph.add_edge(
                            from,
                            to,
                            CallEdge {
                                offset: site.offset,
                                file: file.clone(),
                                // The program picks the implementation while it runs,
                                // so this edge is possible and unproven.
                                confidence: Confidence::FieldBased,
                                origin: EdgeOrigin::Hierarchy(basis),
                            },
                        );
                        seen_sites.insert((file.clone(), site.offset));
                    }
                }

                // The hierarchy points nowhere, so keep the index's own weak answer at
                // the confidence it earned.
                if candidates == 0 {
                    self.add_resolved_site(
                        file, site, reference, resolved, caller, edges, seen_sites,
                    );
                }

                // Nothing to point at, or nowhere to point from: the site is still a
                // call, and stays visible as one.
                let unaccounted = (candidates == 0 && resolved.is_none()) || caller.is_none();
                if unaccounted && seen_sites.insert((file.clone(), site.offset)) {
                    self.unresolved.push(UnresolvedCall {
                        caller,
                        callee_name: site.name.clone(),
                        file: file.clone(),
                        offset: site.offset,
                        confidence: reference.confidence,
                    });
                }
            }
        }
    }

    /// Add the edge a resolved reference already earned.
    #[allow(clippy::too_many_arguments)]
    fn add_resolved_site(
        &mut self,
        file: &Path,
        site: &CallSite,
        reference: &crate::model::Reference,
        resolved: Option<&Symbol>,
        caller: Option<SymbolId>,
        edges: &mut HashSet<(SymbolId, SymbolId, usize)>,
        seen_sites: &mut HashSet<(PathBuf, usize)>,
    ) {
        let (Some(callee), Some(caller_id)) = (resolved, caller) else {
            return;
        };
        if reference.kind == ReferenceKind::Call {
            // Already an edge: the resolved-reference pass owns this site.
            return;
        }
        if !edges.insert((caller_id, callee.id, site.offset)) {
            return;
        }
        let from = self.node_for(caller_id);
        let to = self.node_for(callee.id);
        self.graph.add_edge(
            from,
            to,
            CallEdge {
                offset: site.offset,
                file: file.to_path_buf(),
                confidence: reference.confidence,
                origin: EdgeOrigin::Resolved,
            },
        );
        seen_sites.insert((file.to_path_buf(), site.offset));
    }

    fn node_for(&mut self, id: SymbolId) -> NodeIndex {
        if let Some(existing) = self.nodes.get(&id) {
            return *existing;
        }
        let idx = self.graph.add_node(id);
        self.nodes.insert(id, idx);
        idx
    }

    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    pub fn contains(&self, id: SymbolId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// Functions that call `id`, with the edge that connects them.
    pub fn callers(&self, id: SymbolId) -> Vec<(SymbolId, &CallEdge)> {
        self.neighbours(id, Direction::Incoming)
    }

    /// Functions called by `id`.
    pub fn callees(&self, id: SymbolId) -> Vec<(SymbolId, &CallEdge)> {
        self.neighbours(id, Direction::Outgoing)
    }

    fn neighbours(&self, id: SymbolId, dir: Direction) -> Vec<(SymbolId, &CallEdge)> {
        let Some(node) = self.nodes.get(&id) else {
            return Vec::new();
        };
        let mut out: Vec<(SymbolId, &CallEdge)> = self
            .graph
            .edges_directed(*node, dir)
            .map(|e| {
                let other = match dir {
                    Direction::Incoming => e.source(),
                    Direction::Outgoing => e.target(),
                };
                (self.graph[other], e.weight())
            })
            .collect();
        out.sort_by_key(|(id, edge)| (*id, edge.offset));
        out.dedup_by_key(|(id, _)| *id);
        out
    }

    /// Breadth-first walk from `start`, bounded by `max_depth`.
    pub fn trace(&self, start: SymbolId, direction: Direction2, max_depth: usize) -> TraceResult {
        let mut visited = HashSet::new();
        let mut nodes = Vec::new();
        let mut queue = VecDeque::new();
        let mut cycles = Vec::new();
        let mut unexplored = Vec::new();

        queue.push_back((start, 0usize, None));
        visited.insert(start);

        while let Some((id, depth, via)) = queue.pop_front() {
            nodes.push(TraceNode {
                symbol: id,
                depth,
                caller: via,
            });
            let next = match direction {
                Direction2::Callers => self.callers(id),
                Direction2::Callees => self.callees(id),
            };
            if depth >= max_depth {
                // A node the walk stopped at that still had edges is coverage this answer does
                // not have.
                if !next.is_empty() {
                    unexplored.push(id);
                }
                continue;
            }
            for (other, edge) in next {
                if visited.insert(other) {
                    queue.push_back((other, depth + 1, Some((id, edge.confidence))));
                } else if other == start || nodes.iter().any(|n| n.symbol == other) {
                    cycles.push((id, other));
                }
            }
        }

        cycles.sort();
        cycles.dedup();
        unexplored.sort();
        unexplored.dedup();
        TraceResult {
            start,
            direction,
            nodes,
            cycles,
            unexplored,
        }
    }

    /// The functions within `depth` hops of `start`, and the edges between them.
    pub fn neighbourhood(&self, start: SymbolId, depth: usize) -> Neighbourhood {
        let depth = depth.clamp(1, 8) as i32;
        let mut rank: HashMap<SymbolId, i32> = HashMap::new();
        rank.insert(start, 0);
        let mut edges: Vec<(SymbolId, SymbolId, bool)> = Vec::new();
        let mut more = false;

        for upwards in [true, false] {
            let mut frontier = vec![start];
            for step in 1..=depth {
                let mut next = Vec::new();
                for &id in &frontier {
                    let neighbours = match upwards {
                        true => self.callers(id),
                        false => self.callees(id),
                    };
                    for (other, edge) in neighbours {
                        let (from, to) = match upwards {
                            true => (other, id),
                            false => (id, other),
                        };
                        edges.push((from, to, edge.origin.is_dispatch()));
                        if let std::collections::hash_map::Entry::Vacant(slot) = rank.entry(other) {
                            slot.insert(if upwards { -step } else { step });
                            next.push(other);
                        }
                    }
                }
                if step == depth && !next.is_empty() {
                    more = true;
                }
                frontier = next;
            }
        }

        // An edge to a node the walk never ranked would draw from nowhere.
        edges.retain(|(from, to, _)| rank.contains_key(from) && rank.contains_key(to));
        edges.sort_by_key(|(from, to, hierarchy)| (from.0, to.0, *hierarchy));
        edges.dedup();

        let mut nodes: Vec<(SymbolId, i32)> = rank.into_iter().collect();
        nodes.sort_by_key(|(id, at)| (*at, id.0));
        Neighbourhood {
            start,
            nodes,
            edges,
            more,
        }
    }

    pub fn roots(&self) -> Vec<SymbolId> {
        let mut roots: Vec<SymbolId> = self
            .graph
            .node_indices()
            .filter(|n| {
                self.graph
                    .edges_directed(*n, Direction::Incoming)
                    .next()
                    .is_none()
            })
            .map(|n| self.graph[n])
            .collect();
        roots.sort();
        roots
    }

    /// Everything reachable from any of `seeds`, following calls forwards.
    pub fn reachable_from(&self, seeds: &[SymbolId]) -> HashSet<SymbolId> {
        self.reachable_via(seeds, true)
    }

    /// Everything reachable from `seeds` following **resolved** edges only.
    pub fn reachable_from_resolved(&self, seeds: &[SymbolId]) -> HashSet<SymbolId> {
        self.reachable_via(seeds, false)
    }

    fn reachable_via(&self, seeds: &[SymbolId], hierarchy: bool) -> HashSet<SymbolId> {
        let mut seen: HashSet<SymbolId> = HashSet::new();
        let mut queue: VecDeque<SymbolId> = VecDeque::new();
        for seed in seeds {
            if seen.insert(*seed) {
                queue.push_back(*seed);
            }
        }
        while let Some(id) = queue.pop_front() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            for edge in self.graph.edges_directed(*node, Direction::Outgoing) {
                if !hierarchy && edge.weight().origin.is_dispatch() {
                    continue;
                }
                let callee = self.graph[edge.target()];
                if seen.insert(callee) {
                    queue.push_back(callee);
                }
            }
        }
        seen
    }

    /// Callers that reach `id` only because hierarchy analysis says they might,
    /// with the evidence for each.
    pub fn hierarchy_callers(&self, id: SymbolId) -> Vec<(SymbolId, HierarchyBasis)> {
        let Some(node) = self.nodes.get(&id) else {
            return Vec::new();
        };
        let mut out: Vec<(SymbolId, HierarchyBasis)> = self
            .graph
            .edges_directed(*node, Direction::Incoming)
            .filter_map(|e| match e.weight().origin {
                EdgeOrigin::Hierarchy(basis) => Some((self.graph[e.source()], basis)),
                EdgeOrigin::Resolved
                | EdgeOrigin::FunctionValue
                | EdgeOrigin::FunctionReference
                | EdgeOrigin::Implied => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// How many edges hierarchy analysis contributed, and not resolution.
    pub fn hierarchy_edge_count(&self) -> usize {
        self.graph
            .edge_references()
            .filter(|e| e.weight().origin.is_hierarchy())
            .count()
    }

    /// Counts by what produced each edge: resolution, or one kind of hierarchy
    /// evidence, so candidates never enter the graph unmarked.
    pub fn origin_breakdown(&self) -> BTreeMap<&'static str, usize> {
        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        for edge in self.graph.edge_references() {
            *counts.entry(edge.weight().origin.as_str()).or_default() += 1;
        }
        counts
    }

    /// Every node in the graph, so an exporter can list the graph itself and
    /// not only its size.
    pub fn nodes(&self) -> Vec<SymbolId> {
        self.graph.node_indices().map(|n| self.graph[n]).collect()
    }

    /// Every edge with both of its endpoints.
    pub fn edges(&self) -> Vec<(SymbolId, SymbolId, &CallEdge)> {
        let mut edges: Vec<_> = self
            .graph
            .edge_references()
            .map(|e| (self.graph[e.source()], self.graph[e.target()], e.weight()))
            .collect();
        edges.sort_by(
            |(left_from, left_to, left), (right_from, right_to, right)| {
                (
                    left_from,
                    left_to,
                    left.offset,
                    &left.file,
                    left.confidence,
                    left.origin,
                )
                    .cmp(&(
                        right_from,
                        right_to,
                        right.offset,
                        &right.file,
                        right.confidence,
                        right.origin,
                    ))
            },
        );
        edges
    }

    /// Render as Graphviz DOT.
    pub fn to_dot(&self, index: &Index, root: &Path) -> String {
        let mut out = String::from("digraph calls {\n  rankdir=LR;\n  node [shape=box];\n");
        for node in self.graph.node_indices() {
            let id = self.graph[node];
            if let Some(symbol) = index.symbol(id) {
                // A file outside the root has no relative spelling, so it keeps its
                // full path rather than dropping off the picture.
                let file = symbol.file.strip_prefix(root).unwrap_or(&symbol.file);
                out.push_str(&format!(
                    "  n{} [label=\"{}\\n{}\"];\n",
                    id.0,
                    escape_dot(&symbol.qualified_name()),
                    escape_dot(&file.display().to_string())
                ));
            }
        }
        for edge in self.graph.edge_references() {
            let from = self.graph[edge.source()];
            let to = self.graph[edge.target()];
            // Unproven edges are dashed so a picture cannot overstate certainty, and
            // a dispatch candidate says what made it a candidate.
            let style = if edge.weight().confidence.is_safe_to_rewrite() {
                "solid"
            } else {
                "dashed"
            };
            let label = match edge.weight().origin {
                EdgeOrigin::Resolved => String::new(),
                EdgeOrigin::Hierarchy(basis) => format!(", label=\"{}\"", basis.as_str()),
                EdgeOrigin::FunctionValue => ", label=\"function-value\"".to_string(),
                EdgeOrigin::FunctionReference => ", label=\"function-reference\"".to_string(),
                EdgeOrigin::Implied => ", label=\"implied\"".to_string(),
            };
            out.push_str(&format!(
                "  n{} -> n{} [style={}{}];\n",
                from.0, to.0, style, label
            ));
        }
        out.push_str("}\n");
        out
    }

    /// Counts by resolution tier, so a caller can see how much of the graph is proven.
    pub fn confidence_breakdown(&self) -> BTreeMap<&'static str, usize> {
        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        for edge in self.graph.edge_references() {
            *counts.entry(edge.weight().confidence.as_str()).or_default() += 1;
        }
        counts
    }
}

/// One step of a [`CallGraph::trace`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceNode {
    pub symbol: SymbolId,
    pub depth: usize,
    /// The node we arrived from, and how well that edge resolved.
    pub caller: Option<(SymbolId, Confidence)>,
}

/// The result of walking the call graph.
#[derive(Debug, Clone)]
pub struct TraceResult {
    pub start: SymbolId,
    pub direction: Direction2,
    pub nodes: Vec<TraceNode>,
    /// Edges that closed a cycle; reported and not silently pruned.
    pub cycles: Vec<(SymbolId, SymbolId)>,
    /// Nodes the depth limit stopped at that still had edges beyond them.
    pub unexplored: Vec<SymbolId>,
}

impl TraceResult {
    /// Render as an indented tree.
    pub fn format_tree(&self, index: &Index) -> String {
        let mut out = String::new();
        for node in &self.nodes {
            let name = index
                .symbol(node.symbol)
                .map(|s| s.qualified_name())
                .unwrap_or_else(|| "<unknown>".into());
            let marker = match node.caller {
                Some((_, confidence)) if !confidence.is_safe_to_rewrite() => {
                    format!(" [{}]", confidence.as_str())
                }
                _ => String::new(),
            };
            out.push_str(&format!("{}{}{}\n", "  ".repeat(node.depth), name, marker));
        }
        if !self.cycles.is_empty() {
            out.push_str(&format!("\n{} cycle(s) detected\n", self.cycles.len()));
        }
        if !self.unexplored.is_empty() {
            out.push_str(&format!(
                "\nthe depth limit stopped the walk at {} node(s) that had more beyond \
                 them; raise it to see further\n",
                self.unexplored.len()
            ));
        }
        out
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// The innermost callable whose body contains `offset`.
fn enclosing_callable(index: &Index, file: &Path, offset: usize) -> Option<SymbolId> {
    let info = index.file(file)?;
    let symbols = || info.symbols.iter().filter_map(|id| index.symbol(*id));
    let callable_at = |at: usize, except: Option<SymbolId>| {
        symbols()
            .filter(|s| s.kind.is_callable() && s.full_span.contains_offset(at))
            .filter(|s| Some(s.id) != except)
            .min_by_key(|s| s.full_span.len())
            .map(|s| s.id)
    };
    let defined_with_python_default = symbols()
        .filter(|s| s.language == Language::Python && s.kind == SymbolKind::Parameter)
        .filter(|s| s.full_span.contains_offset(offset) && !s.name_span.contains_offset(offset))
        .min_by_key(|s| s.full_span.len())
        .and_then(|parameter| callable_at(parameter.name_span.start, None));
    callable_at(offset, defined_with_python_default)
}

fn escape_dot(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Languages whose types share one hierarchy namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Family {
    Rust,
    Go,
    Ts,
    Java,
    Python,
}

impl Family {
    /// The family a language belongs to, or `None` when it has no type hierarchy to analyse.
    pub(crate) fn of(language: Language) -> Option<Family> {
        match language {
            Language::Rust => Some(Family::Rust),
            Language::Go => Some(Family::Go),
            Language::TypeScript | Language::Tsx => Some(Family::Ts),
            Language::Java => Some(Family::Java),
            Language::Python => Some(Family::Python),
            // Lean dispatches by type-class search, which finds an instance by the
            // shape of a type and never by a name a call site spells.
            Language::Lean
            | Language::Zig
            | Language::Json
            | Language::Bash
            | Language::Html
            | Language::Css
            | Language::Scss
            | Language::Sass
            | Language::Hcl
            | Language::Yaml
            | Language::Helm
            | Language::Xml
            | Language::Markdown => None,
        }
    }
}

/// A type name within one family.
type TypeKey = (Family, String);

/// A call written in method-call syntax: `receiver.name(...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CallSite {
    /// Byte offset of the method name, which is also the reference's span start.
    offset: usize,
    name: String,
    family: Family,
}

/// One `left = right` shape that can carry a callable value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FunctionValueBinding {
    name: String,
    name_offset: usize,
    value_offset: usize,
    owner: Option<String>,
}

/// A direct return of a name from one callable.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FunctionValueReturn {
    value_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FunctionValueCall {
    name: String,
    offset: usize,
    invokes_result: bool,
}

/// An assignable place that may hold a callable value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum FunctionValueSlot {
    Symbol(SymbolId),
    Name(String),
    RecordField {
        family: Family,
        owner: String,
        name: String,
    },
}

/// The type hierarchy a workspace states outright.
#[derive(Debug, Default)]
pub struct Hierarchy {
    /// Methods an abstraction declares, name to arity: a Rust trait, a Go interface,
    /// a TypeScript interface or class, a Python class.
    declares: HashMap<TypeKey, BTreeMap<String, usize>>,
    /// The same methods, name to the *types* in their signature, where the reader found
    /// them.
    signatures: HashMap<TypeKey, BTreeMap<String, String>>,
    /// Which abstractions declare a given method name, the reverse of `declares`,
    /// so a call site asks about its own name instead of walking every type.
    declarers: HashMap<(Family, String), BTreeSet<String>>,
    /// Subtypes, keyed by the supertype they name: `impl T for X`, `implements`, `extends`, a
    /// Rust supertrait bound, a Python base class list.
    direct_subtypes: HashMap<TypeKey, BTreeSet<String>>,
    /// Go structs keyed by the struct they embed, whose methods they promote.
    embedders: HashMap<String, BTreeSet<String>>,
    /// Concrete method sets, name to arity.
    method_sets: HashMap<TypeKey, BTreeMap<String, usize>>,
    /// Method-call syntax sites per file.
    call_sites: BTreeMap<PathBuf, Vec<CallSite>>,
    /// Places that bind a callable value, with both sides kept as source offsets.
    function_values: BTreeMap<PathBuf, Vec<FunctionValueBinding>>,
    /// A callable whose `return` hands back another callable value.
    function_returns: BTreeMap<PathBuf, Vec<FunctionValueReturn>>,
    /// Every call site: the last name of the callee expression, and its offset.
    calls: BTreeMap<PathBuf, Vec<FunctionValueCall>>,
    passed: BTreeMap<PathBuf, Vec<implied::Passed>>,
    wrapped: BTreeMap<PathBuf, Vec<implied::Wrapped>>,
    implied: BTreeMap<PathBuf, Vec<implied::Implied>>,
    properties: BTreeMap<PathBuf, Vec<usize>>,
    /// Files that failed to read or parse.
    pub gaps: Vec<(PathBuf, String)>,
    /// What this file calls the names it imported under another spelling, local to
    /// original.
    aliases: BTreeMap<String, String>,
}

/// What licenses a hierarchy edge in this language.
fn basis_for(language: Language) -> HierarchyBasis {
    match Family::of(language) {
        Some(Family::Rust) => HierarchyBasis::ImplementedTrait,
        Some(Family::Go) => HierarchyBasis::InterfaceMethodSet,
        _ => HierarchyBasis::DeclaredSupertype,
    }
}

/// Does this kind of symbol name a type that another type can implement or extend?
fn is_type_declaration(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Interface
            | SymbolKind::Trait
            | SymbolKind::Class
            | SymbolKind::Struct
            | SymbolKind::Enum
            | SymbolKind::TypeAlias
    )
}

impl Hierarchy {
    /// Concrete methods that implement `symbol`, when it declares an abstraction.
    pub fn implementations_of(&self, index: &Index, symbol: SymbolId) -> Vec<SymbolId> {
        let Some(declaration) = index.symbol(symbol) else {
            return Vec::new();
        };
        if is_type_declaration(declaration.kind) {
            return self.implementors_of_type(index, symbol);
        }
        if declaration.kind != SymbolKind::Method {
            return Vec::new();
        }
        let Some(family) = Family::of(declaration.language) else {
            return Vec::new();
        };

        // Only a method the abstraction itself declares has implementations; a method
        // on a concrete type already is one.
        let owner = declaration.qualifier.clone().unwrap_or_default();
        let declares_it = self
            .declarers
            .get(&(family, declaration.name.clone()))
            .is_some_and(|owners| owners.contains(&owner));
        if !declares_it {
            return Vec::new();
        }

        let mut found: Vec<SymbolId> = Vec::new();
        for (implementor, _) in self.dispatch_targets(family, &declaration.name) {
            for candidate in index.find_symbols(&declaration.name, None) {
                if candidate.id != symbol
                    && candidate.kind == SymbolKind::Method
                    && candidate.qualifier.as_deref() == Some(implementor.as_str())
                {
                    found.push(candidate.id);
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }

    /// Every type below `name`: its direct subtypes and theirs, transitively.
    pub(crate) fn subtypes_of(&self, family: Family, name: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut queue = vec![name.to_string()];
        while let Some(current) = queue.pop() {
            if let Some(subs) = self.direct_subtypes.get(&(family, current)) {
                for sub in subs {
                    if out.insert(sub.clone()) {
                        queue.push(sub.clone());
                    }
                }
            }
        }
        out
    }

    pub(crate) fn go_structs_promoting(&self, owner: &str, method: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut queue = vec![owner.to_string()];
        while let Some(current) = queue.pop() {
            for outer in self.embedders.get(&current).into_iter().flatten() {
                let shadows = self
                    .method_sets
                    .get(&(Family::Go, outer.clone()))
                    .is_some_and(|methods| methods.contains_key(method));
                if !shadows && out.insert(outer.clone()) {
                    queue.push(outer.clone());
                }
            }
        }
        out
    }

    /// Every method in `symbol`'s dispatch family, itself included.
    pub fn method_group(&self, index: &Index, symbol: SymbolId) -> Vec<SymbolId> {
        let Some(method) = index.symbol(symbol) else {
            return Vec::new();
        };
        if method.kind != SymbolKind::Method {
            return Vec::new();
        }
        let Some(family) = Family::of(method.language) else {
            return Vec::new();
        };
        let owner = method.qualifier.clone().unwrap_or_default();
        let Some(declaring) = self.declarers.get(&(family, method.name.clone())) else {
            return Vec::new();
        };
        let mut abstractions: Vec<String> = Vec::new();
        for abstraction in declaring {
            if !self.declares.contains_key(&(family, abstraction.clone())) {
                continue;
            }
            let reaches = *abstraction == owner
                || self.subtypes(family, abstraction).contains(&owner)
                || (family == Family::Go
                    && self
                        .go_implementors(&(family, abstraction.clone()))
                        .contains(&owner));
            if reaches {
                abstractions.push(abstraction.clone());
            }
        }
        // Only declared relationships expand the family.
        let mut group = Vec::new();
        for abstraction in &abstractions {
            let mut types = self.subtypes(family, abstraction);
            if family == Family::Go {
                types.extend(self.go_implementors(&(family, abstraction.clone())));
            }
            types.insert(abstraction.clone());
            for declared in &types {
                for candidate in index.find_symbols(&method.name, None) {
                    if candidate.kind == SymbolKind::Method
                        && Family::of(candidate.language) == Some(family)
                        && candidate.qualifier.as_deref() == Some(declared.as_str())
                    {
                        group.push(candidate.id);
                    }
                }
            }
        }
        group.sort();
        group.dedup();
        // A family of one is no family: the method dispatches to itself alone,
        // and expanding it would only re-state the symbol.
        if group == [symbol] {
            return Vec::new();
        }
        group
    }

    /// The concrete types that implement an abstraction.
    fn implementors_of_type(&self, index: &Index, symbol: SymbolId) -> Vec<SymbolId> {
        let Some(declaration) = index.symbol(symbol) else {
            return Vec::new();
        };
        let Some(family) = Family::of(declaration.language) else {
            return Vec::new();
        };
        let name = &declaration.name;

        // Go says nothing about who implements what: a type implements an interface by covering
        // its method set, so the method set is the question.
        let mut names = self.subtypes(family, name);
        if family == Family::Go {
            if let Some(required) = self.declares.get(&(family, name.clone())) {
                // An interface with no methods is satisfied by every type in the workspace,
                // which is true and useless.
                if !required.is_empty() {
                    names.extend(self.go_implementors(&(family, name.clone())));
                }
            }
        }
        names.remove(name);

        let mut found: Vec<SymbolId> = Vec::new();
        for implementor in names {
            for candidate in index.find_symbols(&implementor, None) {
                if candidate.id != symbol
                    && is_type_declaration(candidate.kind)
                    && Family::of(candidate.language) == Some(family)
                {
                    found.push(candidate.id);
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }

    /// Read every file in the index that belongs to a family with a hierarchy.
    pub fn scanned(index: &Index) -> std::rc::Rc<Self> {
        thread_local! {
            static SCANS: std::cell::RefCell<HashMap<u64, std::rc::Rc<Hierarchy>>> =
                std::cell::RefCell::new(HashMap::new());
        }
        SCANS.with(|cache| {
            if let Some(hit) = cache.borrow().get(&index.generation) {
                return hit.clone();
            }
            let scanned = std::rc::Rc::new(Self::scan(index));
            let mut cache = cache.borrow_mut();
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(index.generation, scanned.clone());
            scanned
        })
    }

    pub fn scan(index: &Index) -> Self {
        let files: Vec<_> = index
            .files()
            .filter(|(_, info)| Family::of(info.language).is_some())
            .map(|(path, info)| (path, info.language, info.imports.as_slice()))
            .collect();

        #[cfg(feature = "cli")]
        let parts: Vec<_> = {
            use rayon::prelude::*;

            files
                .par_iter()
                .map(|(path, language, imports)| {
                    thread_local! {
                        static WORKER: Parsers = Parsers::new();
                    }
                    WORKER.with(|parsers| Self::scan_file(parsers, path, *language, imports))
                })
                .collect()
        };
        #[cfg(not(feature = "cli"))]
        let parts: Vec<_> = {
            let parsers = Parsers::new();
            files
                .iter()
                .map(|(path, language, imports)| {
                    Self::scan_file(&parsers, path, *language, imports)
                })
                .collect()
        };

        let mut hierarchy = Hierarchy::default();
        for part in parts {
            hierarchy.merge(part);
        }
        hierarchy.gaps.sort();
        hierarchy.gaps.dedup();
        hierarchy
    }

    fn scan_file(
        parsers: &Parsers,
        path: &Path,
        language: Language,
        imports: &[crate::model::Import],
    ) -> Self {
        let mut hierarchy = Hierarchy::default();
        if Family::of(language).is_none() {
            return hierarchy;
        }
        let source = match crate::vfs::read_to_string(path) {
            Ok(source) => source,
            Err(error) => {
                hierarchy.gaps.push((path.to_path_buf(), error.to_string()));
                return hierarchy;
            }
        };
        Self::from_source(parsers, path, language, imports, &source)
    }

    pub fn from_source(
        parsers: &Parsers,
        path: &Path,
        language: Language,
        imports: &[crate::model::Import],
        source: &str,
    ) -> Self {
        let mut hierarchy = Hierarchy::default();
        let Some(family) = Family::of(language) else {
            return hierarchy;
        };
        let parsed = match parsers.parse(language, source) {
            Ok(parsed) => parsed,
            Err(error) => {
                hierarchy.gaps.push((path.to_path_buf(), error.to_string()));
                return hierarchy;
            }
        };

        hierarchy.aliases = imports
            .iter()
            .flat_map(|import| import.names.iter())
            .filter(|name| name.local != name.original)
            .map(|name| (name.local.clone(), name.original.clone()))
            .collect();
        let mut sites: Vec<CallSite> = Vec::new();
        let mut bindings: Vec<FunctionValueBinding> = Vec::new();
        let mut returns: Vec<FunctionValueReturn> = Vec::new();
        let mut calls: Vec<FunctionValueCall> = Vec::new();
        let (mut passed, mut wrapped, mut implied) = (Vec::new(), Vec::new(), Vec::new());
        let mut properties = Vec::new();
        let mut visit = |node: Node| {
            if node.child_count() > 1 {
                implied::collect_table(node, source, &mut bindings);
                implied::collect_passed(node, source, &mut passed, &mut wrapped);
                implied::collect_implied(node, family, source, &mut implied);
                if family == Family::Python {
                    implied::collect_property(node, source, &mut properties);
                }
                collect_function_value(node, family, source, &mut bindings);
                collect_called_name(node, source, &mut calls);
                collect_function_value_return(node, source, &mut returns);
            }
            match family {
                Family::Rust => hierarchy.visit_rust(node, source, &mut sites),
                Family::Go => hierarchy.visit_go(node, source, &mut sites),
                Family::Ts => hierarchy.visit_ts(node, source, &mut sites),
                Family::Java => hierarchy.visit_java(node, source, &mut sites),
                Family::Python => hierarchy.visit_python(node, source, &mut sites),
            }
        };
        walk(parsed.root(), &mut visit);
        if !sites.is_empty() {
            hierarchy.call_sites.insert(path.to_path_buf(), sites);
        }
        if !bindings.is_empty() {
            bindings.sort();
            bindings.dedup();
            hierarchy
                .function_values
                .insert(path.to_path_buf(), bindings);
        }
        if !returns.is_empty() {
            returns.sort();
            returns.dedup();
            hierarchy
                .function_returns
                .insert(path.to_path_buf(), returns);
        }
        if !calls.is_empty() {
            calls.sort();
            calls.dedup();
            hierarchy.calls.insert(path.to_path_buf(), calls);
        }
        if !passed.is_empty() {
            hierarchy.passed.insert(path.to_path_buf(), passed);
        }
        if !wrapped.is_empty() {
            hierarchy.wrapped.insert(path.to_path_buf(), wrapped);
        }
        if !implied.is_empty() {
            hierarchy.implied.insert(path.to_path_buf(), implied);
        }
        if !properties.is_empty() {
            hierarchy.properties.insert(path.to_path_buf(), properties);
        }
        hierarchy
    }

    pub(crate) fn merge(&mut self, other: Self) {
        for (key, methods) in other.declares {
            self.declares.entry(key).or_default().extend(methods);
        }
        for (key, signatures) in other.signatures {
            self.signatures.entry(key).or_default().extend(signatures);
        }
        for (key, owners) in other.declarers {
            self.declarers.entry(key).or_default().extend(owners);
        }
        for (embedded, structs) in other.embedders {
            self.embedders.entry(embedded).or_default().extend(structs);
        }
        for (key, subtypes) in other.direct_subtypes {
            self.direct_subtypes
                .entry(key)
                .or_default()
                .extend(subtypes);
        }
        for (key, methods) in other.method_sets {
            self.method_sets.entry(key).or_default().extend(methods);
        }
        self.call_sites.extend(other.call_sites);
        self.function_values.extend(other.function_values);
        self.function_returns.extend(other.function_returns);
        self.calls.extend(other.calls);
        self.passed.extend(other.passed);
        self.wrapped.extend(other.wrapped);
        self.implied.extend(other.implied);
        self.properties.extend(other.properties);
        self.gaps.extend(other.gaps);
    }

    /// The types a call to `method` could dispatch to, with the evidence for each.
    fn dispatch_targets(&self, family: Family, method: &str) -> Vec<(String, HierarchyBasis)> {
        let mut targets: BTreeMap<String, HierarchyBasis> = BTreeMap::new();
        let mut note = |name: String, basis: HierarchyBasis| {
            targets
                .entry(name)
                .and_modify(|existing| *existing = (*existing).min(basis))
                .or_insert(basis);
        };

        let declaring = match self.declarers.get(&(family, method.to_string())) {
            Some(declaring) => declaring,
            None => return Vec::new(),
        };
        for abstraction in declaring {
            if !self.declares.contains_key(&(family, abstraction.clone())) {
                continue;
            }
            match family {
                // The trait itself keeps its declaration (and any default body)
                // live; `impl Trait for T` supplies the rest.
                Family::Rust => {
                    note(abstraction.clone(), HierarchyBasis::ImplementedTrait);
                    for implementor in self.subtypes(family, abstraction) {
                        note(implementor, HierarchyBasis::ImplementedTrait);
                    }
                }
                Family::Go => {
                    note(abstraction.clone(), HierarchyBasis::InterfaceMethodSet);
                    for implementor in self.go_implementors(&(family, abstraction.clone())) {
                        note(implementor, HierarchyBasis::InterfaceMethodSet);
                    }
                }
                // A caller reaches the declaring class by its own name alone, which is
                // the field-based heuristic, and the label says so.
                Family::Ts | Family::Java => {
                    note(abstraction.clone(), HierarchyBasis::MethodName);
                    for subclass in self.subtypes(family, abstraction) {
                        note(subclass, HierarchyBasis::DeclaredSupertype);
                    }
                }
                // Python gets no name-only tier: bucketing call sites by method name over-links
                // Python badly (PyCG, ICSE'21), so a class outside every hierarchy contributes
                // nothing.
                Family::Python => {
                    let subclasses = self.subtypes(family, abstraction);
                    if subclasses.is_empty() {
                        continue;
                    }
                    note(abstraction.clone(), HierarchyBasis::DeclaredSupertype);
                    for subclass in subclasses {
                        note(subclass, HierarchyBasis::DeclaredSupertype);
                    }
                }
            }
        }
        targets.into_iter().collect()
    }

    /// The attribute family: same-named fields across one declared class chain.
    pub fn field_group(&self, index: &Index, symbol: SymbolId) -> Vec<SymbolId> {
        let Some(field) = index.symbol(symbol) else {
            return Vec::new();
        };
        if field.kind != SymbolKind::Field {
            return Vec::new();
        }
        let Some(family) = Family::of(field.language) else {
            return Vec::new();
        };
        let Some(owner) = field.qualifier.clone() else {
            return Vec::new();
        };
        let mut related: BTreeSet<String> = BTreeSet::new();
        related.insert(owner.clone());
        let mut frontier = vec![owner];
        while let Some(current) = frontier.pop() {
            for ((f, supertype), children) in &self.direct_subtypes {
                if *f == family && children.contains(&current) && related.insert(supertype.clone())
                {
                    frontier.push(supertype.clone());
                }
            }
        }
        for ancestor in related.clone() {
            related.extend(self.subtypes(family, &ancestor));
        }
        index
            .symbols
            .iter()
            .filter(|s| {
                s.kind == SymbolKind::Field && s.name == field.name && s.language == field.language
            })
            .filter(|s| s.qualifier.as_deref().is_some_and(|q| related.contains(q)))
            .map(|s| s.id)
            .collect()
    }

    /// Does the hierarchy know this type at all?
    pub(crate) fn knows(&self, family: Family, name: &str) -> bool {
        let key = (family, name.to_string());
        self.declares.contains_key(&key)
            || self.method_sets.contains_key(&key)
            || self.direct_subtypes.contains_key(&key)
            || self
                .direct_subtypes
                .iter()
                .any(|((f, _), children)| *f == family && children.contains(name))
    }

    /// The owners a receiver of this settled type can dispatch to: the type itself, everything
    /// below it, and the ancestors of all of those.
    pub(crate) fn kin_of(&self, family: Family, name: &str) -> BTreeSet<String> {
        let mut kin: BTreeSet<String> = BTreeSet::new();
        kin.insert(name.to_string());
        kin.extend(self.subtypes(family, name));
        if family == Family::Go {
            kin.extend(self.go_implementors(&(family, name.to_string())));
            for key in self.declares.keys().filter(|(f, _)| *f == family) {
                if kin.iter().any(|t| self.go_implementors(key).contains(t)) {
                    kin.insert(key.1.clone());
                }
            }
            return kin;
        }
        let mut frontier: Vec<String> = kin.iter().cloned().collect();
        while let Some(current) = frontier.pop() {
            for ((f, parent), children) in &self.direct_subtypes {
                if *f != family || !children.contains(&current) {
                    continue;
                }
                if kin.insert(parent.clone()) {
                    frontier.push(parent.clone());
                }
            }
        }
        kin
    }

    /// Types that name `abstraction` as a supertype, transitively.
    fn subtypes(&self, family: Family, abstraction: &str) -> BTreeSet<String> {
        let mut found: BTreeSet<String> = BTreeSet::new();
        let mut frontier: Vec<String> = vec![abstraction.to_string()];

        while let Some(current) = frontier.pop() {
            let Some(children) = self.direct_subtypes.get(&(family, current)) else {
                continue;
            };
            for child in children {
                // A cyclic `extends` is not legal in any of these languages.
                if child != abstraction && found.insert(child.clone()) {
                    frontier.push(child.clone());
                }
            }
        }
        found
    }

    /// Go types whose method set covers `required`.
    fn go_implementors(&self, interface: &TypeKey) -> BTreeSet<String> {
        let Some(required) = self.declares.get(interface) else {
            return BTreeSet::new();
        };
        let wanted = self.signatures.get(interface);
        let mut found = BTreeSet::new();
        for ((family, name), methods) in &self.method_sets {
            if *family != Family::Go {
                continue;
            }
            let covers = required.iter().all(|(method, arity)| {
                if methods.get(method) != Some(arity) {
                    return false;
                }
                // Go decides this by signature.
                match (
                    wanted.and_then(|w| w.get(method)),
                    self.signatures
                        .get(&(Family::Go, name.clone()))
                        .and_then(|s| s.get(method)),
                ) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                }
            });
            if covers {
                found.insert(name.clone());
            }
        }
        found
    }

    fn bases(&self, family: Family, owner: &str) -> Vec<String> {
        self.direct_subtypes
            .iter()
            .filter(|((found, _), children)| *found == family && children.contains(owner))
            .map(|((_, parent), _)| parent.clone())
            .collect()
    }

    fn inherited(&self, family: Family, owner: &str, method: &str) -> BTreeSet<String> {
        let mut seen: BTreeSet<String> = BTreeSet::from([owner.to_string()]);
        let mut level = seen.clone();
        while !level.is_empty() {
            let declaring: BTreeSet<String> = level
                .iter()
                .filter(|name| {
                    self.declares
                        .get(&(family, (*name).clone()))
                        .is_some_and(|methods| methods.contains_key(method))
                })
                .cloned()
                .collect();
            if !declaring.is_empty() {
                return declaring;
            }
            let mut above = BTreeSet::new();
            for ((found, parent), children) in &self.direct_subtypes {
                let joins = *found == family && level.iter().any(|name| children.contains(name));
                if joins && seen.insert(parent.clone()) {
                    above.insert(parent.clone());
                }
            }
            level = above;
        }
        BTreeSet::new()
    }

    fn declare(&mut self, key: TypeKey, method: String, arity: usize) {
        self.declarers
            .entry((key.0, method.clone()))
            .or_default()
            .insert(key.1.clone());
        self.declares.entry(key).or_default().insert(method, arity);
    }

    fn add_supertype(&mut self, key: TypeKey, supertype: String) {
        // `class Sub(Foundation)` names `Base` after `from base import Base as Foundation`.
        let supertype = self.aliases.get(&supertype).cloned().unwrap_or(supertype);
        self.direct_subtypes
            .entry((key.0, supertype))
            .or_default()
            .insert(key.1);
    }

    fn visit_rust(&mut self, node: Node, source: &str, sites: &mut Vec<CallSite>) {
        match node.kind() {
            "trait_item" => {
                let Some(name) = field_text(node, "name", source) else {
                    return;
                };
                let key = (Family::Rust, name);
                if let Some(body) = node.child_by_field_name("body") {
                    for member in named_children(body) {
                        if !matches!(member.kind(), "function_item" | "function_signature_item") {
                            continue;
                        }
                        if let Some(method) = field_text(member, "name", source) {
                            self.declare(key.clone(), method, arity(member));
                        }
                    }
                }
                // `trait Circle: Shape`, implementing Circle implements Shape.
                if let Some(bounds) = node.child_by_field_name("bound") {
                    for supertrait in type_identifiers(bounds, source) {
                        self.add_supertype(key.clone(), supertrait);
                    }
                }
            }
            "impl_item" => {
                let (Some(trait_node), Some(type_node)) = (
                    node.child_by_field_name("trait"),
                    node.child_by_field_name("type"),
                ) else {
                    return;
                };
                let (Some(trait_name), Some(type_name)) = (
                    type_identifiers(trait_node, source).into_iter().next(),
                    type_identifiers(type_node, source).into_iter().next(),
                ) else {
                    return;
                };
                self.add_supertype((Family::Rust, type_name), trait_name);
            }
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if function.kind() == "field_expression" {
                        push_site(function, "field", source, Family::Rust, sites);
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_go(&mut self, node: Node, source: &str, sites: &mut Vec<CallSite>) {
        match node.kind() {
            "type_spec" => {
                let (Some(name), Some(body)) = (
                    field_text(node, "name", source),
                    node.child_by_field_name("type"),
                ) else {
                    return;
                };
                if body.kind() == "struct_type" {
                    let fields = named_children(body)
                        .into_iter()
                        .flat_map(named_children)
                        .filter(|field| field.kind() == "field_declaration")
                        .filter(|field| field.child_by_field_name("name").is_none());
                    for field in fields {
                        let Some(written) = field_text(field, "type", source) else {
                            continue;
                        };
                        let embedded = written.trim_start_matches('*');
                        let embedded = embedded.rsplit('.').next().unwrap_or(embedded);
                        self.embedders
                            .entry(embedded.to_string())
                            .or_default()
                            .insert(name.clone());
                    }
                    return;
                }
                if body.kind() != "interface_type" {
                    return;
                }
                let key = (Family::Go, name);
                for member in named_children(body) {
                    if member.kind() != "method_elem" {
                        continue;
                    }
                    if let Some(method) = field_text(member, "name", source) {
                        if let Some(signature) = go_signature(member, source) {
                            self.signatures
                                .entry(key.clone())
                                .or_default()
                                .insert(method.clone(), signature);
                        }
                        self.declare(key.clone(), method, arity(member));
                    }
                }
            }
            "method_declaration" => {
                let (Some(receiver), Some(method)) = (
                    node.child_by_field_name("receiver"),
                    field_text(node, "name", source),
                ) else {
                    return;
                };
                let Some(owner) = type_identifiers(receiver, source).into_iter().next() else {
                    return;
                };
                if let Some(signature) = go_signature(node, source) {
                    self.signatures
                        .entry((Family::Go, owner.clone()))
                        .or_default()
                        .insert(method.clone(), signature);
                }
                self.method_sets
                    .entry((Family::Go, owner))
                    .or_default()
                    .insert(method, arity(node));
            }
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if function.kind() == "selector_expression" {
                        push_site(function, "field", source, Family::Go, sites);
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_ts(&mut self, node: Node, source: &str, sites: &mut Vec<CallSite>) {
        match node.kind() {
            "class_declaration" | "abstract_class_declaration" | "interface_declaration" => {
                let Some(name) = field_text(node, "name", source) else {
                    return;
                };
                let key = (Family::Ts, name);

                for child in named_children(node) {
                    match child.kind() {
                        // `class C extends B implements I` and `interface I extends J`.
                        "class_heritage" | "extends_type_clause" => {
                            for supertype in heritage_names(child, source) {
                                self.add_supertype(key.clone(), supertype);
                            }
                        }
                        "class_body" | "interface_body" => {
                            for member in named_children(child) {
                                let is_method = matches!(
                                    member.kind(),
                                    "method_definition"
                                        | "method_signature"
                                        | "abstract_method_signature"
                                ) || is_arrow_field(member);
                                if !is_method {
                                    continue;
                                }
                                if let Some(method) = field_text(member, "name", source) {
                                    self.declare(key.clone(), method, arity(member));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if function.kind() == "member_expression" {
                        push_site(function, "property", source, Family::Ts, sites);
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_java(&mut self, node: Node, source: &str, sites: &mut Vec<CallSite>) {
        match node.kind() {
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration" => {
                let Some(name) = field_text(node, "name", source) else {
                    return;
                };
                let key = (Family::Java, name);

                for child in named_children(node) {
                    match child.kind() {
                        // `extends B`, `implements I, J`, `interface I extends J`.
                        "superclass" | "super_interfaces" | "extends_interfaces" => {
                            for supertype in java_supertypes(child, source) {
                                self.add_supertype(key.clone(), supertype);
                            }
                        }
                        "class_body" | "interface_body" | "enum_body" => {
                            // Direct members only: a nested class is visited in its own right,
                            // and its methods are not this type's.
                            for member in named_children(child) {
                                let members = if member.kind() == "enum_body_declarations" {
                                    named_children(member)
                                } else {
                                    vec![member]
                                };
                                for member in members {
                                    if member.kind() != "method_declaration" {
                                        continue;
                                    }
                                    if let Some(method) = field_text(member, "name", source) {
                                        self.declare(key.clone(), method, arity(member));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            // `s.area()` is the call that may dispatch.
            "method_invocation" if node.child_by_field_name("object").is_some() => {
                push_site(node, "name", source, Family::Java, sites);
            }
            _ => {}
        }
    }

    fn visit_python(&mut self, node: Node, source: &str, sites: &mut Vec<CallSite>) {
        match node.kind() {
            "class_definition" => {
                let Some(name) = field_text(node, "name", source) else {
                    return;
                };
                let key = (Family::Python, name);

                if let Some(bases) = node.child_by_field_name("superclasses") {
                    for base in named_children(bases) {
                        // `class C(Base)` and `class C(mod.Base)`. Skip a keyword
                        // argument such as `metaclass=`, which names no base.
                        let base = match base.kind() {
                            "subscript" => base.child_by_field_name("value").unwrap_or(base),
                            _ => base,
                        };
                        let base_name = match base.kind() {
                            "identifier" => Some(text(base, source).to_string()),
                            "attribute" => field_text(base, "attribute", source),
                            _ => None,
                        };
                        if let Some(base_name) = base_name {
                            self.add_supertype(key.clone(), base_name);
                        }
                    }
                }
                if let Some(body) = node.child_by_field_name("body") {
                    for member in named_children(body) {
                        let member = match member.kind() {
                            "decorated_definition" => {
                                member.child_by_field_name("definition").unwrap_or(member)
                            }
                            _ => member,
                        };
                        if member.kind() != "function_definition" {
                            continue;
                        }
                        if let Some(method) = field_text(member, "name", source) {
                            self.declare(key.clone(), method, arity(member));
                        }
                    }
                }
            }
            "call" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if function.kind() == "attribute" {
                        push_site(function, "attribute", source, Family::Python, sites);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every callable a type owns, keyed by family, owning type and method name.
fn methods_by_owner(index: &Index) -> HashMap<(Family, String, String), Vec<SymbolId>> {
    let mut methods: HashMap<(Family, String, String), Vec<SymbolId>> = HashMap::new();
    for symbol in &index.symbols {
        if !symbol.kind.is_callable() {
            continue;
        }
        let (Some(family), Some(owner)) = (Family::of(symbol.language), symbol.qualifier.as_ref())
        else {
            continue;
        };
        methods
            .entry((family, owner.clone(), symbol.name.clone()))
            .or_default()
            .push(symbol.id);
    }
    methods
}

/// The nodes that bind one name to another, per family.
fn binding_kinds(family: Family) -> &'static [&'static str] {
    match family {
        Family::Rust => &[
            "field_initializer",
            "let_declaration",
            "assignment_expression",
            "const_item",
            "static_item",
        ],
        Family::Go => &[
            "keyed_element",
            "assignment_statement",
            "short_var_declaration",
            "var_spec",
            "const_spec",
        ],
        Family::Ts => &["pair", "variable_declarator", "assignment_expression"],
        Family::Java => &["variable_declarator", "assignment_expression"],
        Family::Python => &[
            "assignment",
            "pair",
            "keyword_argument",
            "default_parameter",
            "typed_default_parameter",
        ],
    }
}

/// A bare name put behind another name: `run: candidate`, `let run = candidate`, `h.run =
/// candidate`, `{"run": candidate}`.
fn collect_function_value(
    node: Node,
    family: Family,
    source: &str,
    out: &mut Vec<FunctionValueBinding>,
) {
    const VALUE_FIELDS: [&str; 2] = ["value", "right"];
    const NAME_FIELDS: [&str; 5] = ["name", "left", "key", "field", "pattern"];

    if !binding_kinds(family).contains(&node.kind()) {
        return;
    }

    fn named<'t>(node: Node<'t>, fields: &[&str]) -> Option<Node<'t>> {
        fields
            .iter()
            .find_map(|field| node.child_by_field_name(field))
    }
    // Go labels neither half of `Held{run: candidate}`, so read a three-child node
    // joined by `:` or `=` positionally.
    let unlabelled = || -> Option<(Node<'_>, Node<'_>)> {
        (family == Family::Go
            && node.child_count() == 3
            && matches!(text(node.child(1)?, source), ":" | "="))
        .then(|| (node.child(0), node.child(2)))
        .and_then(|(name, value)| Some((name?, value?)))
    };
    // The value first: two field lookups, and most nodes have neither.
    let (name, value) = match named(node, &VALUE_FIELDS) {
        Some(value) => match named(node, &NAME_FIELDS) {
            Some(name) => (name, value),
            None => return,
        },
        None => match unlabelled() {
            Some(pair) => pair,
            None => return,
        },
    };
    // Go wraps each half of `Held{run: candidate}` in a `literal_element`, so the
    // identifier is one node further down.
    let mut value = value;
    while value.child_count() == 1 {
        value = value.child(0).expect("one child");
    }
    if family == Family::Python && value.kind() == "call" {
        let wrapper = value
            .child_by_field_name("function")
            .map(|function| text(function, source));
        let arguments = value
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        if let (Some("staticmethod" | "classmethod"), [only]) = (wrapper, arguments.as_slice()) {
            value = *only;
        }
    }
    if family == Family::Python && value.kind() == "attribute" {
        value = value.child_by_field_name("attribute").unwrap_or(value);
    }
    if value.child_count() != 0 || !is_plain_name(text(value, source)) {
        return;
    }
    // `a.b = f` binds `b`, and `let f2 = f` binds `f2`.
    let bound = text(name, source);
    let last = bound
        .rsplit(['.', ':'])
        .next()
        .unwrap_or(bound)
        .trim_matches(|c: char| c == '"' || c == '\'' || c.is_whitespace());
    if !is_plain_name(last) {
        return;
    }
    let name_offset = name.start_byte()
        + text(name, source)
            .rfind(last)
            .expect("the last name comes from this node");
    out.push(FunctionValueBinding {
        name: last.to_string(),
        name_offset,
        value_offset: value.start_byte(),
        owner: owning_record(node, source),
    });
}

/// The record a bound name belongs to, where the syntax states one.
fn owning_record(node: Node, source: &str) -> Option<String> {
    let type_name = |n: Node| -> Option<String> {
        let written = text(n, source).trim();
        let last = written
            .rsplit(['.', ':'])
            .next()
            .unwrap_or(written)
            .trim_start_matches(['&', '*'])
            .trim();
        is_plain_name(last).then(|| last.to_string())
    };
    // A record literal with its type written on it.
    let mut here = node;
    for _ in 0..3 {
        let Some(parent) = here.parent() else { break };
        if matches!(parent.kind(), "struct_expression" | "composite_literal") {
            let named = ["name", "type"]
                .iter()
                .find_map(|field| parent.child_by_field_name(field));
            return named.and_then(type_name);
        }
        // `const h: Held = { run: f }`: the annotation on the declarator names it.
        if parent.kind() == "variable_declarator" {
            return parent.child_by_field_name("type").and_then(|annotation| {
                let written = text(annotation, source);
                type_name_of_annotation(written)
            });
        }
        here = parent;
    }
    // `self.run = f` / `this.run = f`: the enclosing class is the record.
    let target = ["left", "name"]
        .iter()
        .find_map(|field| node.child_by_field_name(field))?;
    let receiver = text(target, source);
    let object = receiver.split(['.', ':']).next().unwrap_or("").trim();
    let class_body = node
        .parent()
        .filter(|statement| statement.kind() == "expression_statement")
        .and_then(|statement| statement.parent())
        .and_then(|block| block.parent())
        .filter(|class| class.kind() == "class_definition");
    if let Some(class) = class_body.filter(|_| is_plain_name(receiver)) {
        return class.child_by_field_name("name").and_then(type_name);
    }
    if !matches!(object, "self" | "this") {
        return None;
    }
    let mut at = node;
    while let Some(parent) = at.parent() {
        if parent.kind().contains("class") {
            if let Some(name) = parent.child_by_field_name("name") {
                return type_name(name);
            }
        }
        at = parent;
    }
    None
}

/// The bare type a written annotation names, `": Held"` giving `Held`.
fn type_name_of_annotation(written: &str) -> Option<String> {
    let bare = written.trim().trim_start_matches(':').trim();
    let base = bare.split(['<', '[']).next().unwrap_or(bare).trim();
    let last = base.rsplit(['.', ':']).next().unwrap_or(base).trim();
    (!last.is_empty() && last.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| last.to_string())
}

/// The name a call goes through: the last identifier of the callee.
fn collect_called_name(node: Node, source: &str, out: &mut Vec<FunctionValueCall>) {
    let Some(function) = node.child_by_field_name("function") else {
        return;
    };
    let indexed = matches!(
        function.kind(),
        "subscript" | "subscript_expression" | "index_expression"
    );
    let function = match (indexed, function.named_child(0)) {
        (true, Some(table)) => table,
        _ => function,
    };
    let invokes_result = !indexed && call_expression(function);
    // The name is the last one in the expression.
    let mut node = function;
    loop {
        if node.child_count() == 0 {
            if is_plain_name(text(node, source)) {
                out.push(FunctionValueCall {
                    name: text(node, source).to_string(),
                    offset: node.start_byte(),
                    invokes_result,
                });
                return;
            }
            // A `)` or a `]` ends the expression; the name is before it.
            match previous(node, function) {
                Some(previous) => node = previous,
                None => return,
            }
            continue;
        }
        node = node.child(node.child_count() - 1).expect("a last child");
    }
}

fn call_expression(node: Node) -> bool {
    matches!(node.kind(), "call" | "call_expression")
        || named_children(node).into_iter().any(call_expression)
}

fn collect_function_value_return(node: Node, source: &str, out: &mut Vec<FunctionValueReturn>) {
    if !matches!(node.kind(), "return_expression" | "return_statement") {
        return;
    }
    let Some(mut value) = named_children(node).into_iter().next() else {
        return;
    };
    while value.child_count() == 1 {
        value = value.child(0).expect("one child");
    }
    if value.child_count() == 0 && is_plain_name(text(value, source)) {
        out.push(FunctionValueReturn {
            value_offset: value.start_byte(),
        });
    }
}

fn function_value_slots(
    index: &Index,
    path: &Path,
    offset: usize,
    name: &str,
    owner: Option<&str>,
    name_fallback: bool,
) -> Vec<FunctionValueSlot> {
    let mut slots = Vec::new();
    if let Some(owner) = owner {
        if let Some(family) = index.file(path).and_then(|info| Family::of(info.language)) {
            slots.push(FunctionValueSlot::RecordField {
                family,
                owner: owner.to_string(),
                name: name.to_string(),
            });
        }
    }
    if let Some(symbol) = index.definition_at(path, offset) {
        slots.push(FunctionValueSlot::Symbol(symbol.id));
    }
    if name_fallback {
        slots.push(FunctionValueSlot::Name(name.to_string()));
    }
    slots
}

/// The node before this one, staying inside `root`.
fn previous<'t>(node: Node<'t>, root: Node<'t>) -> Option<Node<'t>> {
    let mut node = node;
    loop {
        if let Some(sibling) = node.prev_sibling() {
            return Some(sibling);
        }
        let parent = node.parent()?;
        if parent == root {
            return None;
        }
        node = parent;
    }
}

/// Whether the text is one identifier, and so could name a function.
fn is_plain_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        && !text.starts_with(|c: char| c.is_ascii_digit())
}

/// Visit every node of a tree, iteratively: a deeply nested expression must not
/// depend on the stack depth of the analysis.
fn walk(root: Node, visit: &mut impl FnMut(Node)) {
    let mut cursor = root.walk();
    loop {
        visit(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

fn field_text(node: Node, field: &str, source: &str) -> Option<String> {
    node.child_by_field_name(field)
        .map(|child| text(child, source).to_string())
}

fn named_children<'a>(node: Node<'a>) -> Vec<Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// Record the method name of a call written as `receiver.name(...)`.
fn push_site(accessor: Node, field: &str, source: &str, family: Family, sites: &mut Vec<CallSite>) {
    if let Some(name) = accessor.child_by_field_name(field) {
        sites.push(CallSite {
            offset: name.start_byte(),
            name: text(name, source).to_string(),
            family,
        });
    }
}

/// Every type name mentioned in a type position, outermost first.
fn type_identifiers(node: Node, source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut visit = |child: Node| {
        if child.kind() == "type_identifier" {
            names.push(text(child, source).to_string());
        }
    };
    walk(node, &mut visit);
    names
}

/// The types a Java `extends` or `implements` clause names.
fn java_supertypes(clause: Node, source: &str) -> Vec<String> {
    let entries: Vec<Node> = named_children(clause)
        .into_iter()
        .flat_map(|child| {
            // `implements` and `interface … extends` wrap their names in a list;
            // `extends B` names one type directly.
            if child.kind() == "type_list" {
                named_children(child)
            } else {
                vec![child]
            }
        })
        .collect();
    entries
        .into_iter()
        .filter_map(|entry| type_identifiers(entry, source).into_iter().next())
        .collect()
}

/// The types in a Go signature, as `(A, B) -> C`.
fn go_signature(node: Node<'_>, source: &str) -> Option<String> {
    /// A type with its package qualifier dropped and its whitespace squeezed out.
    fn unqualified(written: &str) -> String {
        let mut out = String::with_capacity(written.len());
        let mut run = String::new();
        for character in written.chars() {
            if character.is_alphanumeric() || character == '_' || character == '.' {
                run.push(character);
                continue;
            }
            if !run.is_empty() {
                out.push_str(run.rsplit('.').next().unwrap_or(&run));
                run.clear();
            }
            if !character.is_whitespace() {
                out.push(character);
            }
        }
        if !run.is_empty() {
            out.push_str(run.rsplit('.').next().unwrap_or(&run));
        }
        out
    }

    fn types_in(list: Node<'_>, source: &str) -> String {
        let mut out = Vec::new();
        for parameter in named_children(list) {
            if parameter.kind().contains("comment") {
                continue;
            }
            let written = match parameter.child_by_field_name("type") {
                Some(ty) => text(ty, source),
                // A bare type with no name is the whole parameter.
                None => text(parameter, source),
            };
            out.push(unqualified(written));
        }
        out.join(",")
    }

    let parameters = node.child_by_field_name("parameters")?;
    let returns = match node.child_by_field_name("result") {
        Some(result) if result.kind().contains("parameter_list") => types_in(result, source),
        Some(result) => unqualified(text(result, source)),
        None => String::new(),
    };
    Some(format!("({}) -> {returns}", types_in(parameters, source)))
}

/// Names in a TypeScript heritage clause: `extends B implements I, J`.
fn heritage_names(node: Node, source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for clause in named_children(node) {
        // `class_heritage` wraps the clauses; `extends_type_clause` is one itself.
        let parts = match clause.kind() {
            "extends_clause" | "implements_clause" => named_children(clause),
            _ => vec![clause],
        };
        for part in parts {
            // A type argument list belongs to the supertype, not beside it.
            if matches!(
                part.kind(),
                "type_identifier" | "identifier" | "nested_type_identifier"
            ) {
                let name = text(part, source);
                names.push(name.rsplit('.').next().unwrap_or(name).to_string());
            }
        }
    }
    names
}

/// A class field holding an arrow function is a method in everything but spelling,
/// and the fact queries already index it as one.
fn is_arrow_field(node: Node) -> bool {
    node.kind() == "public_field_definition"
        && node.child_by_field_name("value").is_some_and(|value| {
            matches!(
                value.kind(),
                "arrow_function" | "function_expression" | "generator_function"
            )
        })
}

/// How many parameters a declaration takes.
fn arity(node: Node) -> usize {
    let Some(parameters) = node.child_by_field_name("parameters") else {
        return 0;
    };
    let mut count = 0;
    for parameter in named_children(parameters) {
        match parameter.kind() {
            // Go groups names: `(a, b int)` is one declaration of two parameters.
            "parameter_declaration" => {
                let names = named_children(parameter)
                    .iter()
                    .filter(|child| child.kind() == "identifier")
                    .count();
                count += names.max(1);
            }
            // A Rust receiver is not a parameter.
            "self_parameter" | "comment" => {}
            _ => count += 1,
        }
    }
    count
}

fn function_references(index: &Index) -> Vec<(&Reference, SymbolId)> {
    let mut sources: HashMap<&Path, String> = HashMap::new();
    let mut found = Vec::new();
    for reference in &index.references {
        let names_a_value = matches!(
            reference.kind,
            ReferenceKind::Identifier | ReferenceKind::Field
        );
        let target = reference.target.filter(|_| names_a_value);
        let Some(callee) = target.and_then(|id| index.symbol(id)) else {
            continue;
        };
        let declares_it = reference.file == callee.file && reference.span == callee.name_span;
        if !callee.kind.is_callable() || declares_it {
            continue;
        }
        let source = sources
            .entry(reference.file.as_path())
            .or_insert_with(|| crate::vfs::read_to_string(&reference.file).unwrap_or_default());
        let before = source.get(..reference.span.start).unwrap_or_default();
        let line = source[before.rfind('\n').map_or(0, |n| n + 1)..]
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start();
        let imports = ["import ", "from ", "use ", "pub use ", "pub(crate) use "]
            .iter()
            .any(|word| line.starts_with(word))
            || (line.starts_with("export ") && line.contains(" from "));
        if !imports {
            found.push((reference, callee.id));
        }
    }
    found
}

pub fn run_on_load(index: &Index) -> HashSet<SymbolId> {
    let outside = |reference: &Reference| {
        enclosing_callable(index, &reference.file, reference.span.start).is_none()
    };
    let mut found: HashSet<SymbolId> = function_references(index)
        .into_iter()
        .filter(|(reference, _)| outside(reference))
        .map(|(_, callee)| callee)
        .collect();
    for reference in &index.references {
        let target = reference.target.and_then(|id| index.symbol(id));
        let called = reference.kind == ReferenceKind::Call && outside(reference);
        if let Some(callee) = target.filter(|s| called && s.kind.is_callable()) {
            found.insert(callee.id);
        }
    }
    found
}

pub fn called_indirectly(index: &Index) -> HashSet<SymbolId> {
    let mut found = run_on_load(index);
    found.extend(
        function_references(index)
            .into_iter()
            .map(|(_, callee)| callee),
    );
    let mut sources: HashMap<&Path, String> = HashMap::new();
    for symbol in callables(index) {
        let source = sources
            .entry(symbol.file.as_path())
            .or_insert_with(|| crate::vfs::read_to_string(&symbol.file).unwrap_or_default());
        if runs_without_a_call(index, symbol, source) {
            found.insert(symbol.id);
        }
    }
    found
}

fn runs_without_a_call(index: &Index, symbol: &Symbol, source: &str) -> bool {
    let start = symbol.full_span.start.min(source.len());
    let Some(before) = source.get(..start) else {
        return false;
    };
    let line = before.rfind('\n').map_or(0, |n| n + 1);
    let indent = before.len() - line;
    let above = || {
        before[..line]
            .lines()
            .rev()
            .map(str::trim)
            .find(|text| !text.is_empty())
    };
    let name = symbol.name.as_str();
    match symbol.language {
        Language::Python => {
            let special = name.starts_with("__") && name.ends_with("__");
            special
                || before[line..].trim_start().starts_with('@')
                || above().is_some_and(|text| text.starts_with('@'))
        }
        Language::TypeScript | Language::Tsx => {
            let written = source
                .get(start..symbol.name_span.start)
                .unwrap_or_default();
            name == "constructor" || written.split_whitespace().any(|w| w == "get" || w == "set")
        }
        Language::Go => name == "init",
        Language::Java => {
            let marked = source
                .get(start..symbol.name_span.start)
                .unwrap_or_default();
            let overrides = marked.contains("@Override")
                || above().is_some_and(|text| text.starts_with("@Override"));
            let declared_here = index
                .find_symbols(name, None)
                .iter()
                .any(|other| other.id != symbol.id && other.kind == SymbolKind::Method);
            overrides && !declared_here
        }
        Language::Rust => {
            let header = before.lines().rev().find(|text| {
                let depth = text.len() - text.trim_start().len();
                depth < indent && text.trim_start().starts_with("impl")
            });
            let named = header
                .and_then(|text| text.split_once(" for "))
                .map(|(named, _)| {
                    let named = named.rsplit([' ', ':']).next().unwrap_or(named);
                    named.split('<').next().unwrap_or(named).to_owned()
                });
            named.is_some_and(|named| {
                !index
                    .find_symbols(&named, None)
                    .iter()
                    .any(|s| s.kind == SymbolKind::Trait)
            })
        }
        _ => false,
    }
}

/// Symbols that are callable, for reporting.
pub fn callables(index: &Index) -> Vec<&Symbol> {
    index
        .symbols
        .iter()
        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{ScanResult, SourceFile};

    fn workspace(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
        let tmp = tempfile::tempdir().unwrap();
        let mut scanned = ScanResult::default();
        for (name, content) in files {
            let path = tmp.path().join(name);
            crate::vfs::write(&path, content).unwrap();
            scanned.files.push(SourceFile {
                language: crate::lang::detect(&path).unwrap(),
                path,
            });
        }
        (tmp, Index::build_from_scan(&scanned).unwrap())
    }

    fn id_of(index: &Index, name: &str) -> SymbolId {
        let found = index.find_symbols(name, None);
        assert_eq!(found.len(), 1, "expected one '{name}', got {found:?}");
        found[0].id
    }

    #[test]
    fn builds_edges_between_resolved_calls() {
        let (_tmp, index) = workspace(&[(
            "a.rs",
            "fn leaf() {}\nfn middle() { leaf(); }\nfn top() { middle(); }\n",
        )]);
        let cg = CallGraph::build(&index);

        let top = id_of(&index, "top");
        let middle = id_of(&index, "middle");
        let leaf = id_of(&index, "leaf");

        assert_eq!(cg.callees(top).len(), 1);
        assert_eq!(cg.callees(top)[0].0, middle);
        assert_eq!(cg.callers(leaf).len(), 1);
        assert_eq!(cg.callers(leaf)[0].0, middle);
    }

    #[test]
    fn same_name_functions_in_two_files_are_separate_nodes() {
        // funveil's call graph merged these into one node; this must not.
        let (_tmp, index) = workspace(&[
            ("a.rs", "fn parse() {}\nfn a_top() { parse(); }\n"),
            ("b.rs", "fn parse() {}\nfn b_top() { parse(); }\n"),
        ]);
        let cg = CallGraph::build(&index);

        let parses = index.find_symbols("parse", None);
        assert_eq!(parses.len(), 2);

        // Each parse has exactly one caller, and it is the one in its own file.
        for parse in &parses {
            let callers = cg.callers(parse.id);
            assert_eq!(callers.len(), 1, "parse in {:?}", parse.file);
            let caller = index.symbol(callers[0].0).unwrap();
            assert_eq!(caller.file, parse.file);
        }
    }

    #[test]
    fn trace_walks_transitively_with_depth_bound() {
        let (_tmp, index) = workspace(&[(
            "a.rs",
            "fn d() {}\nfn c() { d(); }\nfn b() { c(); }\nfn a() { b(); }\n",
        )]);
        let cg = CallGraph::build(&index);
        let a = id_of(&index, "a");

        let deep = cg.trace(a, Direction2::Callees, 10);
        assert_eq!(deep.len(), 4, "should reach a→b→c→d");

        let shallow = cg.trace(a, Direction2::Callees, 1);
        assert_eq!(shallow.len(), 2, "depth 1 reaches only a→b");
    }

    #[test]
    fn recursion_terminates_and_is_reported() {
        let (_tmp, index) = workspace(&[("a.rs", "fn loops() { loops(); }\n")]);
        let cg = CallGraph::build(&index);
        let loops = id_of(&index, "loops");

        let trace = cg.trace(loops, Direction2::Callees, 100);
        assert_eq!(trace.len(), 1, "a self-call must not revisit");
        assert!(!trace.cycles.is_empty(), "the cycle should be reported");
    }

    #[test]
    fn mutual_recursion_terminates() {
        let (_tmp, index) =
            workspace(&[("a.rs", "fn ping() { pong(); }\nfn pong() { ping(); }\n")]);
        let cg = CallGraph::build(&index);
        let trace = cg.trace(id_of(&index, "ping"), Direction2::Callees, 100);
        assert_eq!(trace.len(), 2);
        assert!(!trace.cycles.is_empty());
    }

    #[test]
    fn unresolved_calls_are_recorded_not_dropped() {
        let (_tmp, index) = workspace(&[("a.rs", "fn caller() { external_thing(); }\n")]);
        let cg = CallGraph::build(&index);
        assert!(
            cg.unresolved
                .iter()
                .any(|u| u.callee_name == "external_thing"),
            "an unresolvable call must still be visible: {:?}",
            cg.unresolved
        );
    }

    #[test]
    fn edges_carry_resolution_confidence() {
        let (_tmp, index) = workspace(&[("a.rs", "fn leaf() {}\nfn top() { leaf(); }\n")]);
        let cg = CallGraph::build(&index);
        let edges = cg.callees(id_of(&index, "top"));
        assert_eq!(edges[0].1.confidence, Confidence::Exact);
        assert_eq!(cg.confidence_breakdown().get("exact"), Some(&1));
    }

    #[test]
    fn reachability_from_a_seed() {
        let (_tmp, index) = workspace(&[(
            "a.rs",
            "fn used() {}\nfn orphan() {}\nfn main() { used(); }\n",
        )]);
        let cg = CallGraph::build(&index);
        let reachable = cg.reachable_from(&[id_of(&index, "main")]);
        assert!(reachable.contains(&id_of(&index, "used")));
        assert!(
            !reachable.contains(&id_of(&index, "orphan")),
            "orphan is not reachable from main"
        );
    }

    #[test]
    fn dot_export_marks_unproven_edges() {
        let (tmp, index) = workspace(&[("a.rs", "fn leaf() {}\nfn top() { leaf(); }\n")]);
        let cg = CallGraph::build(&index);
        let dot = cg.to_dot(&index, tmp.path());
        assert!(dot.starts_with("digraph calls {"));
        assert!(dot.contains("leaf"));
        assert!(dot.contains("style=solid"), "a proven edge should be solid");
    }

    #[test]
    fn a_file_the_hierarchy_pass_cannot_read_is_reported() {
        // The dispatch layer reads files itself.
        let (tmp, index) = workspace(&[(
            "a.rs",
            "trait T { fn m(&self); }\nstruct S;\nimpl T for S { fn m(&self) {} }\n",
        )]);
        std::fs::remove_file(tmp.path().join("a.rs")).unwrap();

        let cg = CallGraph::build(&index);
        assert_eq!(cg.hierarchy_gaps.len(), 1, "got {:?}", cg.hierarchy_gaps);
        assert!(cg.hierarchy_gaps[0].0.ends_with("a.rs"));
    }

    #[test]
    fn a_dispatch_candidate_is_never_a_proven_edge() {
        let (_tmp, index) = workspace(&[(
            "a.rs",
            "trait T { fn m(&self); }\nstruct A;\nstruct B;\nimpl T for A { fn m(&self) {} }\n\
             impl T for B { fn m(&self) {} }\nfn go(t: &dyn T) { t.m(); }\n",
        )]);
        let cg = CallGraph::build(&index);
        assert_eq!(
            cg.hierarchy_edge_count(),
            2,
            "the two impls; the declaration resolves through the receiver's type"
        );
        for (_, edge) in cg.callees(id_of(&index, "go")) {
            assert_eq!(edge.confidence, Confidence::FieldBased);
        }
        assert_eq!(
            cg.origin_breakdown().get("implemented-trait"),
            Some(&2),
            "{:?}",
            cg.origin_breakdown()
        );
    }

    #[test]
    fn methods_are_qualified_in_output() {
        let (tmp, index) = workspace(&[(
            "a.rs",
            "struct S;\nimpl S {\n    fn helper(&self) {}\n    fn run(&self) { self.helper(); }\n}\n",
        )]);
        let cg = CallGraph::build(&index);
        let dot = cg.to_dot(&index, tmp.path());
        assert!(dot.contains("S::helper"), "got:\n{dot}");
    }
}
