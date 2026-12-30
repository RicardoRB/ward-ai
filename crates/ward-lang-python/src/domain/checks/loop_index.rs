//! What the loop checks ask of a whole file, gathered once so that each loop only looks up: which
//! scope's variable every reference means, and which other names reach a variable.
use super::helpers::{bare_name, binding_targets, binding_value, defined_name, is_token, of_kinds, unwrap_any};
use super::read_after::Runs;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, MODULE_ID, ReferenceAccess, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::text;

/// A variable: the scope that owns it and its name.
pub(super) type Key = (usize, String);

/// Places of references, in source order.
#[derive(Default)]
pub(super) struct Offsets(pub(super) Vec<usize>);

impl Offsets {
    pub(super) fn any_in(&self, node: &SyntaxNode) -> bool {
        let first = self.0.partition_point(|&offset| offset < node.span.start_offset());
        self.0.get(first).is_some_and(|&offset| offset < node.span.end_offset())
    }
}

/// Where one variable is referred to.
#[derive(Default)]
pub(super) struct Uses {
    /// The reads made while its scope runs.
    pub(super) reads: Offsets,
    pub(super) writes: Offsets,
    /// The reads made by a function or lambda whenever it is called.
    pub(super) deferred: Offsets,
}

impl Uses {
    /// Whether a function or lambda that stands outside `node` reads the variable.
    pub(super) fn deferred_outside(&self, node: &SyntaxNode) -> bool {
        outside(&self.deferred, node)
    }

    /// Whether the scope reads the variable anywhere but in `node` while it runs.
    pub(super) fn read_outside(&self, node: &SyntaxNode) -> bool {
        outside(&self.reads, node)
    }
}

fn outside(places: &Offsets, node: &SyntaxNode) -> bool {
    let offsets = &places.0;
    offsets.first().is_some_and(|&first| first < node.span.start_offset()) || offsets.last().is_some_and(|&last| last >= node.span.end_offset())
}

/// Which names each scope binds itself, and so which variable a name means.
pub(super) struct Names<'s> {
    pub(super) scopes: &'s UnitScopes,
    bound: HashSet<Key>,
    global: HashSet<Key>,
    nonlocal: HashSet<Key>,
}

pub(super) struct FileIndex<'s> {
    pub(super) names: Names<'s>,
    /// The function and class scopes by the offset where they start.
    owners: HashMap<usize, usize>,
    uses: HashMap<Key, Uses>,
    /// The variable each read means, by the offset of the read.
    read_at: HashMap<usize, Key>,
    /// The functions, lambdas and aliases through which each variable can be reached.
    stands_for: HashMap<Key, HashSet<Key>>,
    /// What running each block does to a variable, filled as the loops ask.
    pub(super) runs: Runs,
}

/// What the tree says about the names that can stand for another.
#[derive(Default)]
struct Holders {
    /// The names of the functions and assigned lambdas, by the offset where their scope starts.
    named: HashMap<usize, Vec<String>>,
    /// `name = source` and `name = source.member`: the offsets of the source and of the name.
    aliases: Vec<(usize, usize)>,
}

impl<'s> Names<'s> {
    fn new(scopes: &'s UnitScopes) -> Self {
        let mut names = Self { scopes, bound: HashSet::new(), global: HashSet::new(), nonlocal: HashSet::new() };
        for scope in scopes.scopes() {
            for binding in &scope.bindings {
                let key = (scope.id, binding.name.clone());
                if binding.has(BindingFlag::Global) {
                    names.global.insert(key);
                } else if binding.has(BindingFlag::Nonlocal) {
                    names.nonlocal.insert(key);
                } else {
                    names.bound.insert(key);
                }
            }
        }
        names
    }

    pub(super) fn is_class(&self, scope: usize) -> bool {
        self.scopes.scopes()[scope].kind == ScopeKind::Class
    }

    pub(super) fn binds(&self, key: &Key) -> bool {
        self.bound.contains(key)
    }

    /// Whether the scope declares the name `global` or `nonlocal`.
    pub(super) fn declares_outward(&self, key: &Key) -> bool {
        self.global.contains(key) || self.nonlocal.contains(key)
    }

    /// The variable that `name` means in the scope `from`.
    pub(super) fn variable(&self, from: usize, name: &str) -> Key {
        (self.resolve(from, name).0, name.to_owned())
    }

    /// The scope that owns the name read in `from`, and the functions and lambdas on the way there.
    /// A class body is only seen by what runs directly in it.
    fn resolve(&self, from: usize, name: &str) -> (usize, Vec<usize>) {
        let mut id = from;
        let mut left = false;
        let mut crossed = Vec::new();
        loop {
            let scope = &self.scopes.scopes()[id];
            let key = (id, name.to_owned());
            let deferring = matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda);
            let owns = self.bound.contains(&key) && !(left && scope.kind == ScopeKind::Class);
            if owns && !self.nonlocal.contains(&key) {
                return (id, crossed);
            }
            if deferring {
                crossed.push(id);
            }
            left |= deferring || scope.kind == ScopeKind::Comprehension;
            match scope.parent {
                Some(parent) if parent >= MODULE_ID && !self.global.contains(&key) => id = parent,
                _ => return (MODULE_ID, crossed),
            }
        }
    }
}

impl<'s> FileIndex<'s> {
    pub(super) fn new(root: &SyntaxNode, scopes: &'s UnitScopes) -> Self {
        let owners = scopes.scopes().iter().filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Class));
        let mut index = Self {
            names: Names::new(scopes),
            owners: owners.map(|scope| (scope.span.start_offset(), scope.id)).collect(),
            uses: HashMap::new(),
            read_at: HashMap::new(),
            stands_for: HashMap::new(),
            runs: Runs::default(),
        };
        index.add_references(&holders(root));
        index
    }

    /// The module, class or function scope whose body the nodes under `ancestors` stand in.
    pub(super) fn scope_around(&self, ancestors: &[&SyntaxNode]) -> usize {
        let definition = ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef"));
        definition.and_then(|node| self.owners.get(&node.span.start_offset())).copied().unwrap_or(MODULE_ID)
    }

    pub(super) fn uses(&self, key: &Key) -> Option<&Uses> {
        self.uses.get(key)
    }

    /// Whether the read at `offset` can reach `variable` through another name.
    pub(super) fn reaches(&self, offset: usize, variable: &Key) -> bool {
        let through = self.stands_for.get(variable);
        through.zip(self.read_at.get(&offset)).is_some_and(|(names, read)| names.contains(read))
    }

    fn add_references(&mut self, holders: &Holders) {
        let mut keys = HashMap::new();
        for reference in self.names.scopes.references() {
            let (owner, crossed) = self.names.resolve(reference.scope, &reference.name);
            let key = (owner, reference.name.clone());
            let offset = reference.span.start_offset();
            let uses = self.uses.entry(key.clone()).or_default();
            if reference.access == ReferenceAccess::Write {
                if crossed.is_empty() {
                    uses.writes.0.push(offset);
                }
            } else {
                let reads = if crossed.is_empty() { &mut uses.reads } else { &mut uses.deferred };
                reads.0.push(offset);
                self.read_at.insert(offset, key.clone());
                self.add_readers(&key, &crossed, holders);
            }
            keys.insert(offset, key);
        }
        for (source, alias) in &holders.aliases {
            if let (Some(source), Some(alias)) = (keys.get(source), keys.get(alias)) {
                self.stands_for.entry(source.clone()).or_default().insert(alias.clone());
            }
        }
    }

    /// The functions and lambdas that read `variable` stand for it under their own names.
    fn add_readers(&mut self, variable: &Key, crossed: &[usize], holders: &Holders) {
        for &id in crossed {
            let scope = &self.names.scopes.scopes()[id];
            let Some(outer) = scope.parent else { continue };
            for name in holders.named.get(&scope.span.start_offset()).into_iter().flatten() {
                let holder = self.names.variable(outer, name);
                self.stands_for.entry(variable.clone()).or_default().insert(holder);
            }
        }
    }
}

fn holders(root: &SyntaxNode) -> Holders {
    let mut holders = Holders::default();
    for visit in of_kinds(root, &["funcdef", "expr_stmt"]) {
        if visit.node.kind == "funcdef" {
            let name = defined_name(visit.node).into_iter();
            holders.named.entry(visit.node.span.start_offset()).or_default().extend(name);
        } else {
            add_assigned(&mut holders, visit.node);
        }
    }
    holders
}

fn add_assigned(holders: &mut Holders, statement: &SyntaxNode) {
    let targets = binding_targets(statement);
    if targets.is_empty() {
        return;
    }
    let value = unwrap_any(binding_value(statement));
    for target in targets {
        let Some(name) = bare_name(target) else { continue };
        if value.kind == "lambdef" {
            holders.named.entry(value.span.start_offset()).or_default().push(name);
        } else if let Some(source) = aliased(value) {
            holders.aliases.push((source.span.start_offset(), unwrap_any(target).span.start_offset()));
        }
    }
}

/// The name that `value` is, or is a member of: `name` or `name.member`, never a call or an item.
fn aliased(value: &SyntaxNode) -> Option<&SyntaxNode> {
    let source = match value.children.as_slice() {
        [receiver, member] if value.kind == "atom_expr" && member.children.first().is_some_and(|dot| is_token(dot, ".")) => unwrap_any(receiver),
        _ => value,
    };
    (source.kind == "NAME" && !text(source).is_empty()).then_some(source)
}
