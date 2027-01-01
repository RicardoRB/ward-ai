//! Builds the scopes of a file while a frontend walks its tree.

use super::model::{
    Binding, BindingFlag, BindingKind, ClassScopes, ImportOrigin, NameReference, ReferenceAccess,
    Scope, ScopeKind,
};
use super::resolver::ScopeResolver;
use super::unit::{BUILTIN_ID, MODULE_ID, UnitScopes};
use crate::domain::ir::Span;
use std::collections::{BTreeSet, HashMap};

struct Pending {
    name: String,
    span: Span,
    access: ReferenceAccess,
    scope: usize,
    /// Whether the name is read where a type is expected, so a binding that is only a value
    /// cannot be the one it names.
    in_type: bool,
}

/// Opens and closes scopes, declares names and records references; [`ScopeBuilder::build`] then
/// resolves every reference. Scope 0 is the builtin scope and scope 1 the module.
pub struct ScopeBuilder {
    class_scopes: ClassScopes,
    pending: Vec<Pending>,
    stack: Vec<usize>,
    spans: Vec<Span>,
    kinds: Vec<ScopeKind>,
    parents: Vec<Option<usize>>,
    open: Vec<bool>,
    bindings: Vec<Vec<Binding>>,
    /// Where the latest binding of each name of a scope is in `bindings`.
    latest: Vec<HashMap<String, usize>>,
}

// Opening, closing and building scopes.
impl ScopeBuilder {
    /// A builder for a file that covers `unit`.
    #[must_use]
    pub fn new(unit: Span, class_scopes: ClassScopes) -> Self {
        let mut builder = Self {
            class_scopes,
            pending: Vec::new(),
            stack: Vec::new(),
            spans: Vec::new(),
            kinds: Vec::new(),
            parents: Vec::new(),
            open: Vec::new(),
            bindings: Vec::new(),
            latest: Vec::new(),
        };
        builder.add(ScopeKind::Builtin, None, unit);
        builder.add(ScopeKind::Module, Some(BUILTIN_ID), unit);
        builder.stack.push(MODULE_ID);
        builder
    }

    fn add(&mut self, kind: ScopeKind, parent: Option<usize>, span: Span) -> usize {
        self.kinds.push(kind);
        self.parents.push(parent);
        self.spans.push(span);
        self.bindings.push(Vec::new());
        self.latest.push(HashMap::new());
        self.open.push(false);
        self.kinds.len() - 1
    }

    /// Opens a scope inside the current one and makes it current.
    pub fn open(&mut self, kind: ScopeKind, span: Span) -> usize {
        let id = self.add(kind, Some(self.current()), span);
        self.stack.push(id);
        id
    }

    /// Makes the enclosing scope current again.
    pub fn close(&mut self) {
        self.stack.pop();
    }

    /// Marks scope `id` open: a name unresolved in it may come from outside the file.
    pub fn mark_open(&mut self, id: usize) {
        self.open[id] = true;
    }

    /// Resolves every reference, in source order, and returns the unit.
    #[must_use]
    pub fn build(self) -> UnitScopes {
        let scopes: Vec<Scope> = (0..self.kinds.len())
            .map(|id| Scope {
                id,
                kind: self.kinds[id],
                parent: self.parents[id],
                span: self.spans[id],
                bindings: self.bindings[id].clone(),
                open: self.open[id],
            })
            .collect();
        let resolver = ScopeResolver::new(&scopes, self.class_scopes);
        let mut uses: Vec<&Pending> = self.pending.iter().collect();
        uses.sort_by_key(|use_| use_.span.start_offset());
        let references = uses.into_iter().map(|use_| resolved(&resolver, use_)).collect();
        UnitScopes::new(scopes.clone(), references)
    }
}

// Looking up the scope that is open.
impl ScopeBuilder {
    /// The id of the current scope.
    #[must_use]
    pub fn current(&self) -> usize {
        self.stack.last().copied().unwrap_or(MODULE_ID)
    }

    /// The scope that encloses scope `id`, `None` for the outermost.
    #[must_use]
    pub fn parent_of(&self, id: usize) -> Option<usize> {
        self.parents[id]
    }

    /// The kind of scope `id`.
    #[must_use]
    pub fn kind_of(&self, id: usize) -> ScopeKind {
        self.kinds[id]
    }

    /// The innermost scope, from the current one outward, whose kind is in `of`; the outermost
    /// scope when none is.
    #[must_use]
    pub fn nearest(&self, of: &[ScopeKind]) -> usize {
        let mut id = self.current();
        while !of.contains(&self.kinds[id]) {
            match self.parents[id] {
                Some(parent) => id = parent,
                None => break,
            }
        }
        id
    }
}

// Declaring names.
impl ScopeBuilder {
    /// The latest binding of `name` declared in scope `id`.
    #[must_use]
    pub fn declared(&self, id: usize, name: &str) -> Option<&Binding> {
        self.latest[id].get(name).map(|&at| &self.bindings[id][at])
    }

    /// Whether scope `id` declares `name`.
    #[must_use]
    pub fn declares(&self, id: usize, name: &str) -> bool {
        self.declared(id, name).is_some()
    }

    /// Declares `name` in the current scope.
    pub fn declare(
        &mut self,
        name: &str,
        kind: BindingKind,
        span: Span,
        flags: BTreeSet<BindingFlag>,
    ) -> Binding {
        self.declare_in(self.current(), name, kind, span, flags)
    }

    /// Declares `name` in scope `id`.
    pub fn declare_in(
        &mut self,
        id: usize,
        name: &str,
        kind: BindingKind,
        span: Span,
        flags: BTreeSet<BindingFlag>,
    ) -> Binding {
        self.push(id, name, kind, span, flags, None)
    }

    /// Declares `name` in the current scope, readable only from `visible_from` on.
    pub fn declare_visible_from(
        &mut self,
        name: &str,
        kind: BindingKind,
        span: Span,
        flags: BTreeSet<BindingFlag>,
        visible_from: usize,
    ) {
        let id = self.current();
        self.push(id, name, kind, span, flags, None);
        if let Some(last) = self.bindings[id].last_mut() {
            last.visible_from = visible_from;
        }
    }

    /// Declares an imported name in the current scope.
    pub fn declare_import(
        &mut self,
        name: &str,
        span: Span,
        origin: ImportOrigin,
        flags: BTreeSet<BindingFlag>,
    ) -> Binding {
        self.push(self.current(), name, BindingKind::Import, span, flags, Some(origin))
    }

    fn push(
        &mut self,
        id: usize,
        name: &str,
        kind: BindingKind,
        span: Span,
        flags: BTreeSet<BindingFlag>,
        origin: Option<ImportOrigin>,
    ) -> Binding {
        let binding = Binding {
            name: name.to_owned(),
            kind,
            declaration: span,
            visible_from: span.start_offset(),
            flags,
            scope: id,
            origin,
        };
        self.latest[id].insert(binding.name.clone(), self.bindings[id].len());
        self.bindings[id].push(binding.clone());
        binding
    }
}

// Recording references.
impl ScopeBuilder {
    /// Records a use of `name` in the current scope.
    pub fn reference(&mut self, name: &str, span: Span, access: ReferenceAccess) {
        self.reference_in(self.current(), name, span, access);
    }

    /// Records a use of `name` in scope `id`.
    pub fn reference_in(&mut self, id: usize, name: &str, span: Span, access: ReferenceAccess) {
        self.pending.push(Pending {
            name: name.to_owned(),
            span,
            access,
            scope: id,
            in_type: false,
        });
    }

    /// Records a read of `name` in the current scope where a type is expected: a variable, a
    /// parameter or a function of that name is a value and is passed over (#1324).
    pub fn type_reference(&mut self, name: &str, span: Span) {
        self.pending.push(Pending {
            name: name.to_owned(),
            span,
            access: ReferenceAccess::Read,
            scope: self.current(),
            in_type: true,
        });
    }
}

fn resolved(resolver: &ScopeResolver<'_>, use_: &Pending) -> NameReference {
    let offset = use_.span.start_offset();
    // A name in a type position prefers a binding that can be a type; without one it is read as
    // any other name, so a value of that name is still the one it resolves to.
    let found = use_
        .in_type
        .then(|| resolver.resolve(&use_.name, use_.scope, offset, true))
        .flatten()
        .or_else(|| resolver.resolve(&use_.name, use_.scope, offset, false));
    NameReference {
        name: use_.name.clone(),
        span: use_.span,
        access: use_.access,
        scope: use_.scope,
        before_declaration: found.as_ref().is_some_and(|found| found.before),
        resolved: found.map(|found| found.binding.clone()),
    }
}
