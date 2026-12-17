//! The check of locals that hide a field of their class, and the class members it reads.

use super::support::{
    ViewedCheck, code, fill, first_identifier, holds_offset, leaf_texts, sort_by_start, text,
};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, Scope, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

const CALL_SIGNATURE: &str = "callSignature";
const METHOD: &str = "methodDefinition";
const MODIFIERS: [&str; 4] = ["public", "private", "protected", "readonly"];

/// The class elements of a class declaration, in source order.
fn elements(declared: &SyntaxNode) -> Vec<&SyntaxNode> {
    code(declared)
        .into_iter()
        .filter(|part| part.kind == "classTail")
        .flat_map(code)
        .filter(|element| element.kind == "classElement")
        .collect()
}

fn is_constructor(element: &SyntaxNode) -> bool {
    code(element).iter().any(|part| {
        part.kind == "constructorDeclaration"
            || part.kind == METHOD
            && leaf_texts(part)
                .first()
                .is_some_and(|first| first == "constructor")
    })
}

fn is_method(element: &SyntaxNode) -> bool {
    code(element)
        .iter()
        .any(|part| part.kind == METHOD || super::support::has_child(part, CALL_SIGNATURE))
}

/// Whether a member of the element is an accessor (`get x()`, `set x(v)`), which is no field, or
/// has an ES-private name (`#x`), which is a namespace of its own and never hidden by a local.
fn is_accessor_or_private(element: &SyntaxNode) -> bool {
    code(element).iter().any(|part| {
        ["getAccessor", "setAccessor", "privateIdentifier"]
            .iter()
            .any(|kind| super::support::has_child(part, kind))
            || code(part).iter().any(|name| name.kind == "classElementName" && super::support::has_child(name, "privateIdentifier"))
    })
}

fn is_field(element: &SyntaxNode) -> bool {
    !is_constructor(element) && !is_method(element) && !is_accessor_or_private(element)
}

/// The parameter nodes of a function or constructor element: children of its parameter list.
fn all_parameters(element: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut parameters = Vec::new();
    for part in &element.children {
        if part.kind == "formalParameterList" || part.kind == "parameterList" {
            parameters.extend(code(part).into_iter().filter(|c| !c.children.is_empty()));
        }
        parameters.extend(all_parameters(part));
    }
    parameters
}

fn starts_with_modifier(parameter: &SyntaxNode) -> bool {
    leaf_texts(parameter)
        .first()
        .is_some_and(|first| MODIFIERS.contains(&first.as_str()))
}

/// The parameter properties of a constructor: parameters with an accessibility modifier or
/// `readonly`.
fn property_parameters(constructor: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_parameters(constructor)
        .into_iter()
        .filter(|parameter| starts_with_modifier(parameter))
        .filter_map(first_identifier)
        .collect()
}

/// Whether the element is declared `static`: a modifier before the name says so.
pub(super) fn is_static(element: &SyntaxNode) -> bool {
    leaf_texts(element)
        .iter()
        .take_while(|word| {
            MODIFIERS.contains(&word.as_str())
                || ["static", "async", "override", "abstract", "declare"].contains(&word.as_str())
        })
        .any(|word| word == "static")
}

/// The names of the fields: field declarations, and the parameter properties of constructors.
/// A static member sees only the static fields, because an instance field is out of its reach.
fn field_names(members: &[&SyntaxNode], from_static: bool) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for element in members {
        if is_field(element) && (!from_static || is_static(element)) {
            names.extend(first_identifier(element).map(text));
        }
        if is_constructor(element) && !from_static {
            names.extend(property_parameters(element).into_iter().map(text));
        }
    }
    names
}

fn is_parameter_property(element: &SyntaxNode, declaration_start: usize) -> bool {
    is_constructor(element)
        && property_parameters(element)
            .iter()
            .any(|name| name.span.start_offset() == declaration_start)
}

fn returns_value(element: &SyntaxNode) -> bool {
    code(element)
        .into_iter()
        .find(|part| part.kind == CALL_SIGNATURE)
        .is_some_and(|call| {
            call.children
                .iter()
                .filter(|part| part.kind == "typeAnnotation")
                .any(|part| text(part).replace(':', "") != "void")
        })
}

/// A setter for the field: a method named `set` plus the field name, one parameter, no value
/// returned.
fn is_setter(element: &SyntaxNode, field: &str) -> bool {
    if !is_method(element) || is_constructor(element) {
        return false;
    }
    let name = first_identifier(element).map(text).unwrap_or_default();
    let mut chars = field.chars();
    let expected = chars.next().map_or_else(String::new, |first| {
        format!("set{}{}", first.to_uppercase(), chars.as_str())
    });
    name == expected && all_parameters(element).len() == 1 && !returns_value(element)
}

/// Reports each parameter or local variable that has the name of a field of its enclosing class,
/// like Checkstyle's `HiddenField`. The class members come from the tree, because the scopes do
/// not bind them.
#[derive(Debug, Clone)]
pub struct HiddenFieldCheck {
    ignore_constructor_parameter: bool,
    ignore_setter: bool,
    message: String,
}

impl HiddenFieldCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(
        ignore_constructor_parameter: bool,
        ignore_setter: bool,
        message: String,
    ) -> Self {
        Self {
            ignore_constructor_parameter,
            ignore_setter,
            message,
        }
    }

    /// The class node of the nearest class scope above the scope, if the tree has it.
    fn enclosing_class<'t>(
        scope: &Scope,
        scopes: &UnitScopes,
        classes: &HashMap<Span, &'t SyntaxNode>,
    ) -> Option<&'t SyntaxNode> {
        let mut ancestor = scopes.parent(scope);
        while let Some(current) = ancestor {
            if current.kind == ScopeKind::Class {
                return classes.get(&current.span).copied();
            }
            ancestor = scopes.parent(current);
        }
        None
    }

    fn hides(&self, declared: &SyntaxNode, scope: &Scope, binding: &Binding) -> bool {
        let members = elements(declared);
        let Some(member) = members
            .iter()
            .find(|element| holds_offset(&element.span, scope.span.start_offset()))
        else {
            return false;
        };
        field_names(&members, is_static(member)).contains(&binding.name)
            && !self.skipped(member, binding)
    }

    /// Whether a member keeps the binding out of the findings: its own parameter property, a
    /// constructor parameter, or a setter's parameter.
    fn skipped(&self, element: &SyntaxNode, binding: &Binding) -> bool {
        binding.kind == BindingKind::Parameter
            && (is_parameter_property(element, binding.declaration.start_offset())
                || self.ignore_constructor_parameter && is_constructor(element)
                || self.ignore_setter && is_setter(element, &binding.name))
    }
}

fn collect_classes<'t>(node: &'t SyntaxNode, classes: &mut HashMap<Span, &'t SyntaxNode>) {
    if node.kind == "classDeclaration" || node.kind == "classExpression" {
        classes.insert(node.span, node);
    }
    for child in &node.children {
        collect_classes(child, classes);
    }
}

impl ViewedCheck for HiddenFieldCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut classes = HashMap::new();
        collect_classes(root, &mut classes);
        let mut found = Vec::new();
        let locals = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Block));
        for scope in locals {
            let Some(declared) = Self::enclosing_class(scope, scopes, &classes) else {
                continue;
            };
            for binding in &scope.bindings {
                let local = matches!(
                    binding.kind,
                    BindingKind::Parameter | BindingKind::Variable | BindingKind::Constant
                );
                if local && self.hides(declared, scope, binding) {
                    found.push(RuleMatch::at(
                        binding.declaration,
                        fill(&self.message, &binding.name),
                    ));
                }
            }
        }
        sort_by_start(&mut found);
        found
    }
}
