//! The scopes and references of one file.

use super::model::{Binding, BindingKind, NameReference, Scope, ScopeKind};
use crate::domain::ir::Span;
use std::collections::{BTreeSet, HashMap};

/// The id of the scope of the names the language provides.
pub const BUILTIN_ID: usize = 0;
/// The id of the scope of the file.
pub const MODULE_ID: usize = 1;

/// The scopes of a file, in creation order, and every reference with its binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitScopes {
    scopes: Vec<Scope>,
    references: Vec<NameReference>,
    uses: HashMap<Binding, Vec<usize>>,
}

impl UnitScopes {
    /// A unit with a builtin scope and an empty module, and no references.
    #[must_use]
    pub fn empty() -> Self {
        let nowhere = Span::NOWHERE;
        let scope = |id, kind, parent| Scope {
            id,
            kind,
            parent,
            span: nowhere,
            bindings: Vec::new(),
            open: false,
        };
        Self::new(
            vec![
                scope(BUILTIN_ID, ScopeKind::Builtin, None),
                scope(MODULE_ID, ScopeKind::Module, Some(BUILTIN_ID)),
            ],
            Vec::new(),
        )
    }

    /// A unit of these scopes and references.
    #[must_use]
    pub fn new(scopes: Vec<Scope>, references: Vec<NameReference>) -> Self {
        let mut uses: HashMap<Binding, Vec<usize>> = HashMap::new();
        for (index, reference) in references.iter().enumerate() {
            if let Some(binding) = &reference.resolved {
                uses.entry(binding.clone()).or_default().push(index);
            }
        }
        Self {
            scopes,
            references,
            uses,
        }
    }

    /// Every scope, by id.
    #[must_use]
    pub fn scopes(&self) -> &[Scope] {
        &self.scopes
    }

    /// Every reference, in source order.
    #[must_use]
    pub fn references(&self) -> &[NameReference] {
        &self.references
    }

    /// The scope of the file.
    #[must_use]
    pub fn module(&self) -> &Scope {
        &self.scopes[MODULE_ID]
    }

    /// The enclosing scope.
    #[must_use]
    pub fn parent(&self, scope: &Scope) -> Option<&Scope> {
        scope.parent.map(|id| &self.scopes[id])
    }

    /// The scopes directly inside `scope`.
    #[must_use]
    pub fn children(&self, scope: &Scope) -> Vec<&Scope> {
        self.scopes
            .iter()
            .filter(|candidate| candidate.parent == Some(scope.id))
            .collect()
    }

    /// Every binding of every scope.
    #[must_use]
    pub fn bindings(&self) -> Vec<&Binding> {
        self.scopes.iter().flat_map(|scope| &scope.bindings).collect()
    }

    /// The references that found no binding.
    #[must_use]
    pub fn unresolved(&self) -> Vec<&NameReference> {
        self.references
            .iter()
            .filter(|reference| reference.resolved.is_none())
            .collect()
    }

    /// The references that resolved to `binding`.
    #[must_use]
    pub fn uses_of(&self, binding: &Binding) -> Vec<&NameReference> {
        self.uses
            .get(binding)
            .map_or_else(Vec::new, |indices| indices.iter().map(|&i| &self.references[i]).collect())
    }

    /// Whether the name may come from outside the file, because an enclosing scope is open.
    #[must_use]
    pub fn is_open(&self, reference: &NameReference) -> bool {
        let mut current = Some(reference.scope);
        while let Some(id) = current {
            if self.scopes[id].open {
                return true;
            }
            current = self.scopes[id].parent;
        }
        false
    }

    /// The unit with a builtin binding for each name that the builtin scope does not declare, and
    /// the unresolved references to those names resolved.
    #[must_use]
    pub fn with_builtins(&self, names: &BTreeSet<String>) -> Self {
        let root = &self.scopes[BUILTIN_ID];
        let mut all = root.bindings.clone();
        for name in names {
            if !root.bindings.iter().any(|binding| &binding.name == name) {
                all.push(builtin(name));
            }
        }
        let by_name: HashMap<&str, &Binding> =
            all.iter().map(|binding| (binding.name.as_str(), binding)).collect();
        let references = self.references.iter().map(|use_| bind(use_, &by_name)).collect();
        let mut scopes = self.scopes.clone();
        scopes[BUILTIN_ID].bindings.clone_from(&all);
        Self::new(scopes, references)
    }
}

fn builtin(name: &str) -> Binding {
    Binding {
        name: name.to_owned(),
        kind: BindingKind::Builtin,
        declaration: Span::NOWHERE,
        visible_from: 0,
        flags: BTreeSet::new(),
        scope: BUILTIN_ID,
        origin: None,
    }
}

fn bind(reference: &NameReference, by_name: &HashMap<&str, &Binding>) -> NameReference {
    match (&reference.resolved, by_name.get(reference.name.as_str())) {
        (None, Some(builtin)) => NameReference {
            resolved: Some((*builtin).clone()),
            before_declaration: false,
            ..reference.clone()
        },
        _ => reference.clone(),
    }
}
