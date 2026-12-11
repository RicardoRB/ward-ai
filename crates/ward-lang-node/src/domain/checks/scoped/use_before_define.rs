//! The check of names used before their declaration.

use super::redeclare::declaration_kinds;
use super::support::{ViewedCheck, covers, fill, nodes_of};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingKind, NameReference, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The kinds of declaration the rule checks, as ESLint's options name them.
#[derive(Debug, Clone, Copy)]
pub struct DefineKinds {
    /// Whether functions are checked.
    pub functions: bool,
    /// Whether classes are checked in nested functions too.
    pub classes: bool,
    /// Whether variables are checked in nested functions too.
    pub variables: bool,
}

/// The TypeScript options: enums, type aliases and interfaces, and the type positions.
#[derive(Debug, Clone, Copy)]
pub struct DefineTypes {
    /// Whether enums are checked in nested functions too.
    pub enums: bool,
    /// Whether type aliases and interfaces are checked.
    pub typedefs: bool,
    /// Whether a use in a type reference is left alone.
    pub ignore_type_references: bool,
}

/// Reports a use of a function, class or variable that comes textually before its declaration,
/// like ESLint `no-use-before-define`. Parameters, imports and types are not checked, and the
/// exports and initializer rules of ESLint are not applied.
#[derive(Debug, Clone)]
pub struct UseBeforeDefineCheck {
    kinds: DefineKinds,
    allow_named_exports: bool,
    types: DefineTypes,
    message: String,
}

/// What the check reads from the tree of a unit.
struct Tree {
    declared: HashMap<usize, String>,
    type_spans: Vec<Span>,
    keyword_spans: Vec<Span>,
    export_spans: Vec<Span>,
}

fn spans_of(root: &SyntaxNode, kind: &str) -> Vec<Span> {
    nodes_of(root, kind).iter().map(|node| node.span).collect()
}

fn within(reference: &Span, spans: &[Span]) -> bool {
    spans.iter().any(|span| covers(span, reference))
}

/// Whether the reference is in a function nested in the scope of the declaration.
fn upper_function(scopes: &UnitScopes, reference: &NameReference, binding: &Binding) -> bool {
    let mut current = scopes.scopes().get(reference.scope);
    while let Some(scope) = current {
        if scope.id == binding.scope {
            return false;
        }
        if scope.kind == ScopeKind::Function {
            return true;
        }
        current = scopes.parent(scope);
    }
    false
}

impl UseBeforeDefineCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(
        kinds: DefineKinds,
        allow_named_exports: bool,
        types: DefineTypes,
        message: String,
    ) -> Self {
        Self {
            kinds,
            allow_named_exports,
            types,
            message,
        }
    }

    fn checked(
        &self,
        scopes: &UnitScopes,
        reference: &NameReference,
        binding: &Binding,
        tree: &Tree,
    ) -> bool {
        match binding.kind {
            BindingKind::Function => self.kinds.functions,
            BindingKind::Class => self.kinds.classes || !upper_function(scopes, reference, binding),
            BindingKind::Variable | BindingKind::Constant => {
                self.kinds.variables || !upper_function(scopes, reference, binding)
            }
            BindingKind::Type => self.type_checked(scopes, reference, binding, tree),
            _ => false,
        }
    }

    /// An enum is checked like a variable, so `enums` skips only the uses in nested functions.
    fn type_checked(
        &self,
        scopes: &UnitScopes,
        reference: &NameReference,
        binding: &Binding,
        tree: &Tree,
    ) -> bool {
        match tree
            .declared
            .get(&binding.declaration.start_offset())
            .map(String::as_str)
        {
            Some("enumDeclaration") => {
                self.types.enums || !upper_function(scopes, reference, binding)
            }
            Some("typeAliasDeclaration" | "interfaceDeclaration") => self.types.typedefs,
            _ => false,
        }
    }

    fn reported(&self, scopes: &UnitScopes, reference: &NameReference, tree: &Tree) -> bool {
        let Some(binding) = &reference.resolved else {
            return false;
        };
        self.checked(scopes, reference, binding, tree)
            && reference.span.start_offset() < binding.declaration.start_offset()
            && !within(&reference.span, &tree.keyword_spans)
            && !(self.types.ignore_type_references && within(&reference.span, &tree.type_spans))
            && !within(&reference.span, &tree.export_spans)
    }
}

impl ViewedCheck for UseBeforeDefineCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let tree = Tree {
            declared: declaration_kinds(root),
            type_spans: spans_of(root, "typeReference"),
            keyword_spans: spans_of(root, "predefinedType"),
            export_spans: if self.allow_named_exports {
                spans_of(root, "exportModuleItems")
            } else {
                Vec::new()
            },
        };
        scopes
            .references()
            .iter()
            .filter(|reference| self.reported(scopes, reference, &tree))
            .map(|reference| RuleMatch::at(reference.span, fill(&self.message, &reference.name)))
            .collect()
    }
}
