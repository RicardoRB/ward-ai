//! The `any` arguments of a call that a typed parameter receives. A callee that is itself `any`
//! has no parameter to violate, and a parameter typed `any` or `unknown` accepts it safely. The
//! signature comes from the call fact, or from the function or method the file itself declares. A
//! parameter that neither gives, or that names a type parameter, is unknown and reports nothing.

use super::declared::{is_guarded, is_narrowed};
use super::operands::is_any_value;
use super::{ARGUMENTS, EXPRESSION, type_of};
use crate::domain::checks::type_text::split_outer;
use crate::domain::checks::written::syntax::{arguments, joined, unwrap};
use crate::domain::checks::written::{Signature, Written, WrittenParameter};
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{ScopeView, Visit, visits};

/// What a parameter does with an `any` argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// It takes `any` safely.
    Accepts,
    /// It asks for a type that the `any` value may not have.
    Violated,
}

/// The unsafe arguments of every call and `new` in `root`.
pub(super) fn find<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts, view: Option<&'a ScopeView>) -> Vec<&'a SyntaxNode> {
    let calls = Calls { root, types, view, written: OnceCell::new() };
    visits(root, &|kind| kind == EXPRESSION).into_iter().flat_map(|visit| calls.unsafe_of(&visit)).collect()
}

/// A call: its node, the nodes above it and its callee.
struct Site<'s, 'a> {
    visit: &'s Visit<'a>,
    callee: &'a SyntaxNode,
}

struct Calls<'a, 't> {
    root: &'a SyntaxNode,
    types: &'t UnitTypeFacts,
    view: Option<&'a ScopeView>,
    written: OnceCell<Written<'a>>,
}

impl<'a> Calls<'a, '_> {
    fn written(&self) -> &Written<'a> {
        self.written.get_or_init(|| Written::new(self.root, self.view))
    }

    fn unsafe_of(&self, visit: &Visit<'a>) -> Vec<&'a SyntaxNode> {
        let [.., callee, list] = visit.node.children.as_slice() else { return Vec::new() };
        if list.kind != ARGUMENTS || callee_is_any(self.types, callee) {
            return Vec::new();
        }
        let site = Site { visit, callee };
        let mut found = Vec::new();
        for (index, (value, spread)) in arguments(list).into_iter().enumerate() {
            if self.is_any(value, &site) && self.verdict_at(&site, index, spread) == Some(Verdict::Violated) {
                found.push(value);
            }
            // what follows a spread has no known position
            if spread {
                break;
            }
        }
        found
    }

    /// Whether the argument is `any`: by its type fact, or, with none, as the file writes it.
    fn is_any(&self, value: &'a SyntaxNode, site: &Site<'_, 'a>) -> bool {
        if type_of(self.types, value).is_some() {
            return is_any_value(self.types, value);
        }
        let ancestors = &site.visit.ancestors;
        self.written().type_of(value, ancestors).is_some_and(|ty| ty == "any")
            && !is_narrowed(self.root, &joined(unwrap(value)))
            && !is_guarded(self.root, &joined(unwrap(value)))
    }

    /// What the parameter at `index` does with the argument; a spread one fills that parameter and
    /// every later one, so each of them has to ask for a type.
    fn verdict_at(&self, site: &Site<'_, 'a>, index: usize, spread: bool) -> Option<Verdict> {
        if !spread {
            return self.verdict(site, index);
        }
        let mut current = index;
        loop {
            let verdict = self.verdict(site, current)?;
            if verdict == Verdict::Accepts || self.is_last(site, current) {
                return Some(verdict);
            }
            current += 1;
        }
    }

    fn is_last(&self, site: &Site<'_, 'a>, index: usize) -> bool {
        match self.types.call_target(&site.visit.node.span) {
            Some(target) if !target.parameters.is_empty() => index + 1 >= target.parameters.len(),
            _ => self.signature(site).is_none_or(|signature| index + 1 >= signature.parameters.len()),
        }
    }

    fn verdict(&self, site: &Site<'_, 'a>, index: usize) -> Option<Verdict> {
        let verdict = match self.types.call_target(&site.visit.node.span) {
            Some(target) if !target.parameters.is_empty() => fact_verdict(target, index, &enclosing_type_parameters(&site.visit.ancestors)),
            _ => self.written_verdict(site, index),
        }?;
        // the facts name the first overload that fits an `any` argument, but a later one may take it
        let overloaded = verdict == Verdict::Violated && self.an_overload_takes_any(site, index);
        Some(if overloaded { Verdict::Accepts } else { verdict })
    }

    /// The signature of a callee that is a function of the file, or a method called on `this` or
    /// on a class of the file.
    fn signature(&self, site: &Site<'_, 'a>) -> Option<Signature> {
        let callee = unwrap(site.callee);
        match callee.children.as_slice() {
            [object, dot, member] if dot.kind == "'.'" && joined(object) == "this" => {
                self.written().method_signature(&joined(member), &site.visit.ancestors)
            }
            [object, dot, member] if dot.kind == "'.'" => self.written().static_signature(object, &joined(member)),
            _ => self.written().signature_of(callee),
        }
    }

    fn an_overload_takes_any(&self, site: &Site<'_, 'a>, index: usize) -> bool {
        self.written().overload_signatures(site.callee).iter().any(|signature| {
            parameter_at(&signature.parameters, index).is_some_and(written_takes_any)
        })
    }

    fn written_verdict(&self, site: &Site<'_, 'a>, index: usize) -> Option<Verdict> {
        let signature = self.signature(site)?;
        let parameter = parameter_at(&signature.parameters, index)?;
        if written_takes_any(parameter) {
            return Some(Verdict::Accepts);
        }
        let ty = parameter.type_text.as_deref()?;
        let mut generics = enclosing_type_parameters(&site.visit.ancestors);
        generics.extend(signature.type_parameters.iter().cloned());
        (!mentions(ty, &generics) && self.is_known_type(ty)).then_some(Verdict::Violated)
    }

    /// Whether every member of a written type is one the file can be sure is no `any`: an imported
    /// name may be an alias of `any`.
    fn is_known_type(&self, ty: &str) -> bool {
        split_outer(ty, '|').into_iter().filter(|member| !member.is_empty()).all(|member| {
            let member = member.strip_prefix("readonly ").unwrap_or(member).trim_end_matches("[]");
            let name = member.split('<').next().unwrap_or(member);
            KEYWORD_TYPES.contains(&name)
                || member.starts_with(['{', '(', '"', '\'', '['])
                || member.starts_with(|first: char| first.is_ascii_digit())
                || self.written().is_declared_type(name)
                || self.written().enum_members(name).is_some()
        })
    }
}

const KEYWORD_TYPES: [&str; 10] =
    ["string", "number", "boolean", "bigint", "symbol", "object", "null", "undefined", "never", "Array"];

/// Whether a callee is `any`, or a member read from an `any` value, which reads as `any` too.
fn callee_is_any(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    is_any_value(types, node)
        || matches!(node.children.as_slice(), [object, dot, _] if dot.kind == "'.'" && callee_is_any(types, object))
}

/// Whether a parameter takes an `any` value safely: it is `any` or `unknown`, or an array of them.
fn accepts_any(parameter: &TypeRef) -> bool {
    let element = |name: &str| matches!(name, "any" | "unknown");
    split_outer(&parameter.name, '|').into_iter().any(element) && parameter.array_depth <= 1
        || ["Array<any>", "Array<unknown>", "ReadonlyArray<any>", "ReadonlyArray<unknown>"].contains(&parameter.name.as_str())
}

/// The verdict of the call fact, none when the parameter is missing or names a type parameter.
fn fact_verdict(target: &CallTarget, index: usize, generics: &[String]) -> Option<Verdict> {
    let parameter = target.parameters.get(index).or_else(|| target.is_varargs.then(|| target.parameters.last()).flatten())?;
    if accepts_any(parameter) {
        return Some(Verdict::Accepts);
    }
    let generic = mentions(&parameter.name, &target.type_parameters) || mentions(&parameter.name, generics);
    (!generic).then_some(Verdict::Violated)
}

fn parameter_at(parameters: &[WrittenParameter], index: usize) -> Option<&WrittenParameter> {
    parameters.get(index).or_else(|| parameters.last().filter(|last| last.rest))
}

fn written_takes_any(parameter: &WrittenParameter) -> bool {
    let Some(ty) = parameter.type_text.as_deref() else { return true };
    let element = if parameter.rest { ty.strip_suffix("[]").unwrap_or(ty) } else { ty };
    matches!(element, "any" | "unknown" | "any[]" | "unknown[]" | "Array<any>" | "Array<unknown>")
}

/// Whether a printed type names one of `type_parameters` anywhere in it.
fn mentions(ty: &str, type_parameters: &[String]) -> bool {
    ty.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$')))
        .any(|word| type_parameters.iter().any(|name| name == word))
}

/// The type parameters that the functions and classes around a place declare.
fn enclosing_type_parameters(ancestors: &[&SyntaxNode]) -> Vec<String> {
    ancestors.iter().flat_map(|node| crate::domain::checks::written::type_parameter_names(node)).collect()
}
