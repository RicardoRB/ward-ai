//! Reports `new` on a name that does not start with a capital letter and a call without `new` of
//! one that does. The spelling is wrong only where the file or the project chose the name, and a
//! UI component or a decorator factory is capitalised on purpose, so the check asks who chose the
//! name and what the name holds. A call that gives a decorator is one of a decorator factory,
//! whether or not it stands behind an `@`. A name that another package, the platform or a value of another object chose is left
//! alone, and so is a callee that nothing known says anything about.

use crate::domain::checks::TYPED_NODES;
use super::new_cap_component::{LocalTypes, Signature, is_component_function, is_element_factory};
use crate::domain::checks::written::syntax::arguments;
use crate::domain::checks::scoped::support::sort_by_start;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, Visit, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "singleExpression";
/// The standard names that are called without `new` to convert or to build a value.
const STANDARD: [&str; 11] =
    ["Array", "Boolean", "Date", "Error", "Function", "Number", "Object", "RegExp", "String", "Symbol", "BigInt"];

/// The check with the message of each finding.
#[derive(Debug, Clone)]
pub struct NewCapCheck(pub String);

impl RuleCheck for NewCapCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&TYPED_NODES, &[FactKind::Type, FactKind::Call])
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        self.misspelled(root, views, &UnitTypeFacts::default())
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.misspelled(root, views, types)
    }
}

/// A call or a `new` whose callee is a plain name with the wrong first letter.
struct Candidate<'t> {
    node: &'t SyntaxNode,
    /// The name token of the callee.
    name: &'t SyntaxNode,
    /// The callee of a call, which the type facts are asked about; none for `new`.
    callee: Option<&'t SyntaxNode>,
}

/// What the file says about the value of a declared name.
enum Declared<'t> {
    Class,
    /// A function, with the written type of the variable that holds it.
    Function { function: &'t SyntaxNode, annotation: Option<&'t SyntaxNode> },
    /// Bound by `require`, a renamed import or a default import: the local name is written here.
    Chosen,
    /// A name that a module of the project gave: `{ name } = require('./x')`.
    Project,
    /// A shorthand of a destructured value or of a package: another object named it.
    Foreign,
}

/// What the check reads of the whole unit.
struct Known<'u> {
    types: &'u UnitTypeFacts,
    /// The declarations by the offset of the declared name.
    declared: BTreeMap<usize, Declared<'u>>,
    /// The bindings of the names that are read, by the offset of the reading token.
    bindings: BTreeMap<usize, &'u Binding>,
    /// The names used as a JSX tag, as the element of a factory call or as a decorator.
    used_as_component: BTreeSet<String>,
    local_types: LocalTypes<'u>,
}

impl NewCapCheck {
    fn misspelled(&self, root: &SyntaxNode, views: &UnitViews, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(view) = views.scopes.as_ref() else { return Vec::new() };
        let candidates: Vec<Candidate<'_>> =
            visits(root, &|kind| kind == EXPRESSION).iter().filter_map(candidate).collect();
        if candidates.is_empty() {
            return Vec::new();
        }
        let known = Known::read(root, view, types);
        let mut found: Vec<RuleMatch> = candidates
            .iter()
            .filter(|candidate| known.is_wrong(candidate))
            .map(|candidate| RuleMatch::at(candidate.node.span, self.0.clone()))
            .collect();
        sort_by_start(&mut found);
        found
    }
}

/// `new lower ...` or `Capital(...)`.
fn candidate<'t>(visit: &Visit<'t>) -> Option<Candidate<'t>> {
    let node = visit.node;
    match node.children.as_slice() {
        [new, name, ..] if leaf_text(new) == "new" && name.kind == "identifier" => {
            let name = leaves(name).first().copied()?;
            starts_with(name, |first| first.is_ascii_lowercase()).then_some(Candidate { node, name, callee: None })
        }
        [callee, arguments] if arguments.kind == "arguments" => {
            let [inner] = callee.children.as_slice() else { return None };
            if !matches!(inner.kind.as_str(), "identifierName" | "identifier") {
                return None;
            }
            let name = leaves(inner).first().copied()?;
            let capital = starts_with(name, |first| first.is_ascii_uppercase()) && !STANDARD.contains(&leaf_text(name));
            capital.then_some(Candidate { node, name, callee: Some(callee) })
        }
        _ => None,
    }
}

fn starts_with(name: &SyntaxNode, wanted: impl Fn(char) -> bool) -> bool {
    leaf_text(name).chars().next().is_some_and(wanted)
}

impl<'u> Known<'u> {
    fn read(root: &'u SyntaxNode, view: &'u ScopeView, types: &'u UnitTypeFacts) -> Self {
        let bindings = view
            .scopes()
            .references()
            .iter()
            .filter_map(|reference| reference.resolved.as_ref().map(|binding| (reference.span.start_offset(), binding)))
            .collect();
        Self { types, declared: declarations(root), bindings, used_as_component: used_as_component(root), local_types: LocalTypes::read(root) }
    }

    fn is_wrong(&self, candidate: &Candidate<'_>) -> bool {
        let Some(binding) = self.bindings.get(&candidate.name.span.start_offset()) else { return false };
        match candidate.callee {
            None => self.project_names_it(binding),
            Some(callee) => self.is_no_component(binding, callee, candidate),
        }
    }

    /// Whether the name of a constructor was chosen by this file or by the project.
    fn project_names_it(&self, binding: &Binding) -> bool {
        match binding.kind {
            BindingKind::Class | BindingKind::Function => true,
            BindingKind::Import => chosen_here(binding) || is_relative_import(binding),
            BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter => {
                !matches!(self.declared.get(&offset(&binding.declaration)), Some(Declared::Foreign))
            }
            BindingKind::Type | BindingKind::Builtin => false,
        }
    }

    /// Whether a capitalised callee is known to be something that is not a component or a
    /// decorator factory, and was named by this file or the project.
    fn is_no_component(&self, binding: &Binding, callee: &SyntaxNode, candidate: &Candidate<'_>) -> bool {
        // a call that gives a decorator is a decorator factory, which is capitalised on purpose
        let decorator = binding.kind != BindingKind::Class && self.types.function_result(&candidate.node.span).is_some();
        let used = decorator || self.used_as_component.contains(leaf_text(candidate.name));
        if binding.kind == BindingKind::Class {
            return true;
        }
        if binding.kind == BindingKind::Import {
            return !used && self.import_is_no_component(binding, callee, candidate.node);
        }
        match self.declared.get(&offset(&binding.declaration)) {
            Some(Declared::Class) => true,
            Some(Declared::Function { function, annotation }) => !used && !is_component_function(function, *annotation, &self.local_types),
            Some(Declared::Chosen) => !used && !self.typed_component(callee, candidate.node),
            Some(Declared::Project) => !used && self.typed_plain_function(callee, candidate.node),
            Some(Declared::Foreign) | None => false,
        }
    }

    fn import_is_no_component(&self, binding: &Binding, callee: &SyntaxNode, call: &SyntaxNode) -> bool {
        if chosen_here(binding) {
            return !self.typed_component(callee, call);
        }
        is_relative_import(binding) && self.typed_plain_function(callee, call)
    }

    /// Whether the facts say that the callee takes `children` or returns an element.
    fn typed_component(&self, callee: &SyntaxNode, call: &SyntaxNode) -> bool {
        self.signature(callee, call).is_some_and(|signature| signature.is_component())
    }

    /// Whether the facts know the callee as a function whose signature shows it is no component.
    /// A return type that is not written, or is `any`, says nothing: a component returns elements.
    fn typed_plain_function(&self, callee: &SyntaxNode, call: &SyntaxNode) -> bool {
        let is_function = self.types.type_of(&callee.span).is_some_and(|ty| {
            let name = ty.display();
            name.starts_with("typeof ") || Signature::of_printed(&name).is_some()
        });
        let says_result = |signature: &Signature| signature.returns.as_deref().is_some_and(|ty| !matches!(ty, "any" | "unknown"));
        let signature = self.signature(callee, call);
        is_function && signature.is_some_and(|signature| says_result(&signature) && !signature.is_component())
    }

    /// The signature from the printed type of the callee, which keeps the return type of a
    /// generic function that the call cannot settle, or else from the target of the call.
    fn signature(&self, callee: &SyntaxNode, call: &SyntaxNode) -> Option<Signature> {
        let printed = self.types.type_of(&callee.span).and_then(|ty| Signature::of_printed(&ty.display()));
        printed.or_else(|| self.types.call_target(&call.span).map(Signature::of_call))
    }
}

fn offset(span: &Span) -> usize {
    span.start_offset()
}

/// A default or namespace import, or a renamed one: the local name is written in this file.
fn chosen_here(binding: &Binding) -> bool {
    binding
        .origin
        .as_ref()
        .is_some_and(|origin| matches!(origin.member.as_str(), "default" | "*") || origin.member != binding.name)
}

fn is_relative_import(binding: &Binding) -> bool {
    binding.origin.as_ref().is_some_and(|origin| is_relative(&origin.specifier))
}

fn is_relative(specifier: &str) -> bool {
    matches!(specifier, "." | "..") || specifier.starts_with("./") || specifier.starts_with("../")
}

/// The names that a JSX tag, an element factory or a decorator uses: all three are capitalised by
/// their own convention.
fn used_as_component(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|kind| matches!(kind, "jsxElementName" | "decoratorCallExpression" | EXPRESSION))
        .into_iter()
        .filter_map(|visit| match visit.node.kind.as_str() {
            "jsxElementName" => Some(text(visit.node)),
            "decoratorCallExpression" => visit.node.children.first().map(text),
            _ => built_element(visit.node),
        })
        .collect()
}

/// The name that a call of an element factory gets as its element: its first argument.
fn built_element(call: &SyntaxNode) -> Option<String> {
    let [callee, list] = call.children.as_slice() else { return None };
    if list.kind != "arguments" || !is_element_factory(callee) {
        return None;
    }
    let (value, spread) = arguments(list).into_iter().next()?;
    let name = leaves(value);
    let [only] = name.as_slice() else { return None };
    (!spread).then(|| leaf_text(only).to_owned())
}

/// What each declaration of the unit says about its name.
fn declarations(root: &SyntaxNode) -> BTreeMap<usize, Declared<'_>> {
    let mut declared = BTreeMap::new();
    // a shorthand property of a pattern takes the name that the destructured value gives it
    for property in visits(root, &|kind| kind == "propertyAssignment") {
        if let Some(name) = shorthand_name(property.node) {
            declared.insert(offset(&name.span), Declared::Foreign);
        }
    }
    for visit in visits(root, &|kind| matches!(kind, "functionDeclaration" | "variableDeclaration")) {
        match visit.node.kind.as_str() {
            "functionDeclaration" => record_function(visit.node, &mut declared),
            _ => record_variable(visit.node, &mut declared),
        }
    }
    declared
}

/// The name of `{ name }`, which TypeScript writes as a key and JavaScript as an expression.
fn shorthand_name(property: &SyntaxNode) -> Option<&SyntaxNode> {
    let first = property.children.first().filter(|first| {
        first.kind == "identifierOrKeyWord"
            || (first.kind == EXPRESSION && matches!(first.children.as_slice(), [only] if only.kind == "identifier"))
    })?;
    let keyed = property.children.iter().any(|child| leaf_text(child) == ":");
    (!keyed).then(|| leaves(first).first().copied()).flatten()
}

fn record_function<'t>(declaration: &'t SyntaxNode, declared: &mut BTreeMap<usize, Declared<'t>>) {
    if let Some(name) = declaration.children.iter().find(|child| child.kind == "identifier").and_then(|name| leaves(name).first().copied())
    {
        declared.insert(offset(&name.span), Declared::Function { function: declaration, annotation: None });
    }
}

fn record_variable<'t>(declaration: &'t SyntaxNode, declared: &mut BTreeMap<usize, Declared<'t>>) {
    let Some(target) = declaration.children.first().map(unwrapped) else { return };
    let value = declaration.children.iter().skip(1).find(|child| child.kind == EXPRESSION);
    let annotation = declaration.children.iter().find(|child| child.kind == "typeAnnotation");
    if target.kind == "objectLiteral" {
        if let Some(specifier) = value.and_then(required_module) {
            record_required_pattern(target, is_relative(&specifier), declared);
        }
        return;
    }
    let Some(name) = leaves(target).first().copied().filter(|_| matches!(target.kind.as_str(), "identifierOrKeyWord" | "identifier")) else { return };
    let kind = value.and_then(|value| declared_value(value, annotation));
    if let Some(kind) = kind {
        declared.insert(offset(&name.span), kind);
    }
}

/// The target of a declaration: JavaScript wraps it in `assignable`, TypeScript does not.
fn unwrapped(target: &SyntaxNode) -> &SyntaxNode {
    match target.children.as_slice() {
        [only] if target.kind == "assignable" => only,
        _ => target,
    }
}

/// `{ a, b: c } = require('x')`: a renamed name is written here, a shorthand is the module's.
fn record_required_pattern(pattern: &SyntaxNode, relative: bool, declared: &mut BTreeMap<usize, Declared<'_>>) {
    for property in pattern.children.iter().filter(|child| child.kind == "propertyAssignment") {
        if let Some(name) = shorthand_name(property) {
            let kind = if relative { Declared::Project } else { Declared::Foreign };
            declared.insert(offset(&name.span), kind);
        } else if let Some(name) = property.children.last().and_then(|value| leaves(value).last().copied()) {
            declared.insert(offset(&name.span), Declared::Chosen);
        }
    }
}

/// What a variable holds, when its initial value says it.
fn declared_value<'t>(value: &'t SyntaxNode, annotation: Option<&'t SyntaxNode>) -> Option<Declared<'t>> {
    if value.children.first().is_some_and(|first| leaf_text(first) == "class") {
        return Some(Declared::Class);
    }
    if required_module(value).is_some() {
        return Some(Declared::Chosen);
    }
    let is_function = value.children.first().is_some_and(|first| first.kind == "anonymousFunction");
    is_function.then_some(Declared::Function { function: value, annotation })
}

/// The module of `require('module')`.
fn required_module(value: &SyntaxNode) -> Option<String> {
    let [callee, arguments] = value.children.as_slice() else { return None };
    if arguments.kind != "arguments" || text(callee) != "require" {
        return None;
    }
    let literal = leaves(arguments).into_iter().find(|leaf| leaf.kind == "StringLiteral")?;
    let quoted = leaf_text(literal);
    Some(quoted.get(1..quoted.len().saturating_sub(1))?.to_owned())
}
