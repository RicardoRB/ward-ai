//! Finds the binding a name refers to.

use super::model::{Binding, BindingFlag, BindingKind, ClassScopes, Scope, ScopeKind};
use std::collections::HashMap;

pub(super) struct Found<'a> {
    pub(super) binding: &'a Binding,
    pub(super) before: bool,
}

pub(super) struct ScopeResolver<'a> {
    scopes: &'a [Scope],
    class_scopes: ClassScopes,
    /// The bindings of each scope by name, in the order the scope holds them.
    named: Vec<HashMap<&'a str, Vec<&'a Binding>>>,
}

impl<'a> ScopeResolver<'a> {
    pub(super) fn new(scopes: &'a [Scope], class_scopes: ClassScopes) -> Self {
        let named = scopes
            .iter()
            .map(|scope| {
                let mut named: HashMap<&str, Vec<&Binding>> = HashMap::new();
                for binding in &scope.bindings {
                    named.entry(binding.name.as_str()).or_default().push(binding);
                }
                named
            })
            .collect();
        Self {
            scopes,
            class_scopes,
            named,
        }
    }

    /// The binding `name` refers to; with `in_type` the name is read where a type is expected.
    pub(super) fn resolve(
        &self,
        name: &str,
        from: usize,
        offset: usize,
        in_type: bool,
    ) -> Option<Found<'a>> {
        self.search(name, from, Some(from), offset, in_type)
    }

    fn search(
        &self,
        name: &str,
        start: usize,
        first: Option<usize>,
        offset: usize,
        in_type: bool,
    ) -> Option<Found<'a>> {
        let mut current = first;
        while let Some(id) = current {
            let scope = &self.scopes[id];
            let own = id == start || self.holds_type_parameters_in(start, id);
            let candidates = self.candidates(id, name, own, in_type);
            if !candidates.is_empty() {
                let found = self.choose(&candidates, start, offset);
                if !is_alias(found.binding, scope) {
                    return Some(found);
                }
                let next = if found.binding.has(BindingFlag::Global) {
                    Some(self.module_of(id))
                } else {
                    scope.parent
                };
                return self.search(name, start, next, offset, in_type);
            }
            current = scope.parent;
        }
        None
    }

    fn module_of(&self, id: usize) -> usize {
        let mut current = id;
        while self.scopes[current].kind != ScopeKind::Module {
            match self.scopes[current].parent {
                Some(parent) => current = parent,
                None => break,
            }
        }
        current
    }

    /// Whether `start` is a block right under the class `id`, which where class scopes are skipped
    /// holds the type parameters of a definition of that class and sees the class's names.
    fn holds_type_parameters_in(&self, start: usize, id: usize) -> bool {
        let block = &self.scopes[start];
        block.kind == ScopeKind::Block && block.parent == Some(id)
    }

    fn candidates(&self, id: usize, name: &str, own: bool, in_type: bool) -> Vec<&'a Binding> {
        let scope = &self.scopes[id];
        if scope.kind == ScopeKind::Class && self.class_scopes == ClassScopes::Skipped && !own {
            return Vec::new();
        }
        self.named[id]
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .filter(|binding| !(in_type && is_value_only(binding)))
            .collect()
    }

    fn choose(&self, candidates: &[&'a Binding], start: usize, offset: usize) -> Found<'a> {
        let latest = candidates
            .iter()
            .rev()
            .find(|candidate| candidate.declaration.start_offset() <= offset);
        match latest {
            Some(binding) => Found {
                binding,
                before: false,
            },
            None => Found {
                binding: candidates[0],
                before: self.is_before(candidates[0], start),
            },
        }
    }

    fn is_before(&self, binding: &Binding, start: usize) -> bool {
        let hoisted_function =
            binding.kind == BindingKind::Function && binding.has(BindingFlag::Hoisted);
        let comprehension = self.scopes[binding.scope].kind == ScopeKind::Comprehension;
        !hoisted_function && !comprehension && self.body(start) == self.body(binding.scope)
    }

    fn body(&self, id: usize) -> Option<usize> {
        let mut current = Some(id);
        while let Some(scope) = current {
            let kind = self.scopes[scope].kind;
            if matches!(kind, ScopeKind::Function | ScopeKind::Lambda | ScopeKind::Module) {
                return Some(scope);
            }
            current = self.scopes[scope].parent;
        }
        None
    }
}

fn is_alias(binding: &Binding, scope: &Scope) -> bool {
    scope.kind != ScopeKind::Module
        && (binding.has(BindingFlag::Global) || binding.has(BindingFlag::Nonlocal))
}

/// Whether the binding can only be read as a value, never as a type.
const fn is_value_only(binding: &Binding) -> bool {
    matches!(
        binding.kind,
        BindingKind::Variable | BindingKind::Parameter | BindingKind::Function | BindingKind::Constant
    )
}
