//! `swift-array-init`: `map { $0 }`, which `Array(…)` writes. An `Optional` or a `Result` has a
//! `map` too and is no sequence, so the rule is silent where the file declares the receiver as one.
use super::nil_coalescing::{member, named, postfix_optionality};
use super::nil_declarations::{Declarations, Optionality, Read};
use super::trees::{compact, token};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The check of the rule.
pub struct ArrayInit {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for ArrayInit {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut candidates = Vec::new();
        identity_maps(root, None, &mut candidates);
        if candidates.is_empty() {
            return Vec::new();
        }
        let declarations = Declarations::of(root);
        let scopes: HashMap<*const SyntaxNode, usize> =
            declarations.expressions().iter().map(|&(expression, scope)| (std::ptr::from_ref(expression), scope)).collect();
        candidates
            .into_iter()
            .filter(|candidate| {
                let scope = candidate.expression.and_then(|expression| scopes.get(&std::ptr::from_ref(expression))).copied().unwrap_or(0);
                let read = Read { scope, offset: candidate.call.span.start_offset() };
                !wraps_one_value(&declarations, read, candidate.receiver)
            })
            .map(|candidate| RuleMatch::at(candidate.call.span, self.message.clone()))
            .collect()
    }
}

/// One `receiver.map { $0 }` and the innermost expression it is part of.
struct IdentityMap<'a> {
    call: &'a SyntaxNode,
    receiver: &'a SyntaxNode,
    expression: Option<&'a SyntaxNode>,
}

/// Each `receiver.map { $0 }` below `node`.
fn identity_maps<'a>(node: &'a SyntaxNode, mut expression: Option<&'a SyntaxNode>, found: &mut Vec<IdentityMap<'a>>) {
    if node.kind == "expression" {
        expression = Some(node);
    }
    if let Some(receiver) = identity_map_receiver(node) {
        found.push(IdentityMap { call: node, receiver, expression });
    }
    node.children.iter().for_each(|child| identity_maps(child, expression, found));
}

fn identity_map_receiver(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, closure] = node.children.as_slice() else { return None };
    let identity = node.kind == "postfix_expression" && closure.kind == "trailing_closure" && compact(closure) == "{$0}";
    match callee.children.as_slice() {
        [receiver, dot, name] if identity && token(dot) == Some(".") && compact(name) == "map" => Some(receiver),
        _ => None,
    }
}

/// Whether the declarations of the file say that `receiver` is an `Optional` or a `Result`.
fn wraps_one_value(declarations: &Declarations<'_>, read: Read, receiver: &SyntaxNode) -> bool {
    if postfix_optionality(declarations, read, receiver) != Optionality::Unknown {
        return true;
    }
    let written = match receiver.children.as_slice() {
        [callee, arguments] if arguments.kind == "function_call_argument_clause" => {
            named(callee).map(|name| declarations.written_results(name, read)).or_else(|| member(callee).map(|_| Vec::new()))
        }
        _ => named(receiver).map(|name| declarations.written_types(name, read)),
    };
    written.is_some_and(|types| {
        !types.is_empty()
            && types.into_iter().all(|type_| {
                type_.is_some_and(|type_| {
                    let (marks, core) = declarations.types.peel(type_);
                    marks > 0 || declarations.types.standard_generic(core).is_some_and(|(name, _)| name == "Result")
                })
            })
    })
}
