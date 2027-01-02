//! A call, in a loop, of a method of the same class that compiles the same regular expression on
//! every call: the pattern is built again on each pass.
use crate::domain::checks::jnodes::{kid, kids, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPES: [&str; 3] = ["classDeclaration", "enumDeclaration", "recordDeclaration"];

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == "statement" && node.children.first().is_some_and(|first| matches!(first.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// Whether `call`, a `methodCall` named `compile`, sits behind `Pattern.` and gets one written
/// string, with no name in it, as its pattern.
fn compiles_constant(expression: &SyntaxNode) -> bool {
    let [receiver, dot, call] = expression.children.as_slice() else { return false };
    let on_pattern = matches!(text(receiver).as_str(), "Pattern" | "java.util.regex.Pattern");
    if dot.kind != "'.'" || call.kind != "methodCall" || !on_pattern || call.children.first().map(text).as_deref() != Some("compile") {
        return false;
    }
    let Some(arguments) = kid(call, "arguments").and_then(|a| kid(a, "expressionList")) else { return false };
    let Some(first) = arguments.children.first() else { return false };
    let leaves = all_descendants(first);
    leaves.iter().any(|n| n.kind == "STRING_LITERAL") && !leaves.iter().any(|n| n.kind == "identifier" || n.kind == "methodCall")
}

/// Whether the result of the compile is stored in a variable that outlives the call.
fn stored(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.last().is_some_and(|parent| parent.kind == "expression" && parent.children.iter().any(|c| c.kind == "'='"))
}

/// The methods of a type that compile one constant pattern and are the only method of their name.
fn compiling_methods(declaration: &SyntaxNode) -> Vec<(String, usize)> {
    let methods: Vec<&SyntaxNode> = all_descendants(declaration).into_iter().filter(|n| n.kind == "methodDeclaration").collect();
    methods
        .iter()
        .filter(|m| methods.iter().filter(|other| name(other) == name(m)).count() == 1)
        .filter(|m| {
            visits(m, &|k| k == "expression")
                .iter()
                .any(|v| compiles_constant(v.node) && !stored(&v.ancestors))
        })
        .map(|m| (name(m), kid(m, "formalParameters").map_or(0, |p| kids(p, "formalParameter").len())))
        .collect()
}

/// The name and argument count of a call to a method of the same class: `name(..)` or `this.name(..)`.
fn own_call(expression: &SyntaxNode) -> Option<(String, usize)> {
    let call = match expression.children.as_slice() {
        [call] if call.kind == "methodCall" => call,
        [this, dot, call] if text(this) == "this" && dot.kind == "'.'" && call.kind == "methodCall" => call,
        _ => return None,
    };
    let arguments = kid(call, "arguments").map_or(0, |a| kid(a, "expressionList").map_or(0, |l| kids(l, "expression").len()));
    Some((name(call), arguments))
}

/// A loop in a type that calls one of the methods that compile a constant pattern.
pub fn pattern_compile_in_loop_indirect() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        let mut seen = BTreeSet::new();
        for declaration in visits(root, &|k| TYPES.contains(&k)) {
            let compiling = compiling_methods(declaration.node);
            if compiling.is_empty() {
                continue;
            }
            let own_loops = visits(declaration.node, &|k| k == "statement")
                .into_iter()
                .filter(|v| is_loop(v.node) && !v.ancestors.iter().skip(1).any(|a| TYPES.contains(&a.kind.as_str())));
            for looped in own_loops {
                for call in visits(looped.node, &|k| k == "expression") {
                    let Some(called) = own_call(call.node).filter(|c| compiling.contains(c)) else { continue };
                    if seen.insert(call.node.span.start_offset()) {
                        hits.push(Hit::with(call.node.span, called.0));
                    }
                }
            }
        }
        hits
    })
}
