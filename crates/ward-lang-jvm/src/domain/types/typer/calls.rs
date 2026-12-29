//! Types method invocations: which method a call reaches and what it returns.
use super::{Typed, Typer, key};
use crate::domain::types::classes::Classes;
use crate::domain::types::hierarchy::Found;
use crate::domain::types::jtype::{JType, NULL};
use crate::domain::types::model::{CONSTRUCTOR, JvmMethod};
use crate::domain::types::overload::Argument;
use crate::domain::types::syntax::{child, children, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The arguments of an invocation: their nodes and what is known about them.
pub(in crate::domain::types) struct Prepared<'a> {
    pub nodes: Vec<&'a SyntaxNode>,
    pub arguments: Vec<Argument>,
}

impl Prepared<'_> {
    pub(in crate::domain::types) fn none() -> Self {
        Prepared { nodes: Vec::new(), arguments: Vec::new() }
    }
}

impl Typer {
    /// The class whose members a value of `ty` has.
    pub(in crate::domain::types) fn site_of(&self, ty: &JType) -> Option<JType> {
        match ty {
            JType::Class { .. } => Some(ty.clone()),
            JType::Array(_) => Some(JType::object()),
            JType::Var(name) => match self.scope.bounds().get(name).cloned().flatten() {
                Some(bound) if bound != *ty => self.site_of(&bound),
                _ => Some(JType::object()),
            },
            JType::Wildcard { bound: Some(bound), upper: true } => self.site_of(bound),
            JType::Wildcard { .. } => Some(JType::object()),
            JType::Primitive(_) => None,
        }
    }

    /// Types `name(args)` with no qualifier.
    pub(super) fn unqualified_call(&mut self, call: &SyntaxNode) -> Typed {
        let prepared = self.prepare(call);
        let name = call.children.first().map(crate::domain::types::syntax::text).unwrap_or_default();
        if name == "this" || name == "super" {
            return self.constructor_call(&name, &prepared);
        }
        let candidates = self.unqualified_candidates(&name);
        let typed = self.resolve(&candidates, &prepared);
        self.record(call, &typed);
        typed
    }

    /// The methods of the nearest enclosing class that has one, else those of the static imports.
    fn unqualified_candidates(&self, name: &str) -> Vec<Found<JvmMethod>> {
        let mut unread = Vec::new();
        let mut candidates = Vec::new();
        for owner in self.scope.enclosing() {
            if candidates.is_empty() {
                candidates = self.classes.lookup(&self.classes.self_type(owner), name, &mut unread);
            }
        }
        if candidates.is_empty() {
            let exists = |candidate: &str| self.classes.exists(candidate);
            for owner in self.scope.static_owners(&exists, name) {
                let found = self.classes.lookup(&JType::class(&owner), name, &mut unread);
                candidates.extend(found.into_iter().filter(|found| found.member.is_static()));
            }
        }
        Classes::pass_on(&mut candidates, &unread);
        candidates
    }

    fn constructor_call(&mut self, keyword: &str, prepared: &Prepared<'_>) -> Typed {
        let owner = self.scope.enclosing().first().cloned();
        let site = if keyword == "this" {
            owner.map(|name| self.classes.self_type(&name))
        } else {
            owner.and_then(|name| self.classes.find(&name)).and_then(|class| class.superclass.clone())
        };
        let candidates = site.map(|found| self.classes.methods(&found, CONSTRUCTOR)).unwrap_or_default();
        self.resolve(&candidates, prepared)
    }

    /// Types `qualifier.name(args)`.
    pub(super) fn qualified_call(&mut self, qualifier: &Typed, call: &SyntaxNode) -> Typed {
        let prepared = self.prepare(call);
        let name = call.children.first().map(text).unwrap_or_default();
        let site = qualifier.named.clone().or_else(|| qualifier.ty.as_ref().and_then(|ty| self.site_of(ty)));
        let candidates = site.map(|found| self.classes.methods(&found, &name)).unwrap_or_default();
        let typed = self.resolve(&candidates, &prepared);
        self.record(call, &typed);
        typed
    }

    /// Types the arguments of the call or creator `node`.
    pub(in crate::domain::types) fn prepare<'a>(&mut self, node: &'a SyntaxNode) -> Prepared<'a> {
        let nodes: Vec<&'a SyntaxNode> = child(node, "arguments")
            .and_then(|arguments| child(arguments, "expressionList"))
            .map(|list| children(list, "expression"))
            .unwrap_or_default();
        let arguments = nodes.iter().map(|argument| self.argument(argument)).collect();
        Prepared { nodes, arguments }
    }

    fn argument(&mut self, node: &SyntaxNode) -> Argument {
        if let Some(lambda) = Self::lambda_of(node) {
            return Argument { arity: Some(self.lambda_parameters(lambda).len()), ..Argument::default() };
        }
        if Self::is_reference(node) {
            return Argument { reference: true, ..Argument::default() };
        }
        let ty = self.expression(node, None).ty;
        // The walk leaves the `null` literal of Java without a type, and `null` fits every class.
        let unknown = ty.is_none() && text(node) != "null";
        Argument { unknown, ..Argument::of(ty) }
    }

    /// Picks the method among `candidates` and types the call.
    pub(in crate::domain::types) fn resolve(&mut self, candidates: &[Found<JvmMethod>], prepared: &Prepared<'_>) -> Typed {
        let chosen = self.classes.select(candidates, &prepared.arguments);
        let mut bound = chosen.as_ref().map(|found| self.classes.infer(found, &prepared.arguments)).unwrap_or_default();
        let variables: HashSet<String> =
            chosen.iter().flat_map(|found| found.member.type_params.iter().map(|p| p.name.clone())).collect();
        self.deferred_all(prepared, chosen.as_ref(), &mut bound, &variables);
        let Some(chosen) = chosen else { return Typed::default() };
        let returned = chosen.member.returns.substitute(&chosen.bindings).substitute(&bound);
        let needed = self.varargs_array_needed(candidates, prepared, &chosen);
        Typed { varargs_array_needed: needed, ..Typed::maybe(Self::cleanup(&returned, &variables)).with_call(chosen) }
    }
}

/// Whether the elements of an array passed as the variadic argument can be written out.
impl Typer {
    /// Whether the call would not stay the same with the elements of the array passed as its
    /// variadic argument written out: a lone `null` or array element would be taken as the array,
    /// and overload resolution may find no method, or another one.
    fn varargs_array_needed(&self, candidates: &[Found<JvmMethod>], prepared: &Prepared<'_>, chosen: &Found<JvmMethod>) -> bool {
        let parameters = Classes::erased_params(chosen);
        if !chosen.member.is_varargs() || prepared.nodes.len() != parameters.len() {
            return false;
        }
        let (Some(last), Some(array)) = (prepared.nodes.last(), parameters.last()) else { return false };
        let Some(elements) = initializer_elements(last) else { return false };
        let component = match prepared.arguments.last().and_then(|argument| argument.ty.as_ref()) {
            Some(JType::Array(component)) => Some(component.as_ref().clone()),
            _ => None,
        };
        let written: Vec<Argument> = elements.iter().map(|element| self.element_argument(element, component.as_ref())).collect();
        if let [only] = written.as_slice()
            && self.taken_as_array(only, array)
        {
            return true;
        }
        let mut arguments = prepared.arguments[..parameters.len() - 1].to_vec();
        arguments.extend(written);
        self.classes.select(candidates, &arguments).is_none_or(|other| Classes::erased_params(&other) != parameters)
    }

    fn taken_as_array(&self, element: &Argument, array: &JType) -> bool {
        element.ty.as_ref().is_some_and(|ty| ty.is_null() || matches!(ty, JType::Array(_)) && self.classes.assignable(ty, array, false))
    }

    /// What the walk found out about an element of an array initializer; a nested initializer has
    /// the type of the elements of the array.
    fn element_argument(&self, element: &SyntaxNode, component: Option<&JType>) -> Argument {
        let Some(expression) = child(element, "expression") else { return Argument::of(component.cloned()) };
        // The walk leaves the `null` literal of Java without a type.
        if text(expression) == "null" {
            return Argument::of(Some(JType::class(NULL)));
        }
        if let Some(lambda) = Self::lambda_of(expression) {
            return Argument { arity: Some(self.lambda_parameters(lambda).len()), ..Argument::default() };
        }
        if Self::is_reference(expression) {
            return Argument { reference: true, ..Argument::default() };
        }
        Argument::of(self.expressions.get(&key(&expression.span)).and_then(|typed| typed.ty.clone()))
    }
}

/// The elements of the initializer of the array that `argument` creates.
fn initializer_elements(argument: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let creator = child(argument, "creator")?;
    let initializer = child(child(creator, "arrayCreatorRest")?, "arrayInitializer")?;
    Some(children(initializer, "variableInitializer"))
}
