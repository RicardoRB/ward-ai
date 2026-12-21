//! Checks that read a call's tokens, so text inside a string literal is never taken for code.
use super::helpers::of_kinds;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The tokens of the attribute call `.name(`: the dot, the name and the parenthesis.
const ATTRIBUTE_CALL_TOKENS: usize = 3;
/// The tokens of a call to `subprocess.run(`: the module, a dot, the function and the parenthesis.
const SUBPROCESS_RUN_TOKENS: usize = 4;
/// The tokens of a bare `super()` call.
const SUPER_CALL: [&str; 3] = ["super", "(", ")"];

const DUNDERS: [&str; 45] = [
    "abs", "add", "and", "bool", "contains", "delitem", "eq", "float", "floordiv", "ge", "getitem",
    "gt", "iadd", "iand", "ifloordiv", "ilshift", "imatmul", "imod", "imul", "int", "invert",
    "ior", "ipow", "irshift", "isub", "itruediv", "ixor", "le", "len", "lshift", "lt", "matmul",
    "mod", "mul", "ne", "neg", "or", "pos", "pow", "rshift", "setitem", "str", "sub", "truediv",
    "xor",
];

fn tokens(node: &SyntaxNode) -> Vec<String> {
    leaves(node).into_iter().map(text).collect()
}

/// A call such as `value.__add__(other)`, which the operator or builtin replaces; a call through
/// `super()` is the only way to reach the parent's method and is not reported.
#[must_use]
pub fn dunder_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let words = tokens(visit.node);
            words.windows(ATTRIBUTE_CALL_TOKENS).enumerate().any(|(at, window)| {
                let [dot, name, open] = window else {
                    return false;
                };
                let method = name
                    .strip_prefix("__")
                    .and_then(|n| n.strip_suffix("__"))
                    .is_some_and(|n| DUNDERS.contains(&n));
                let through_super = at >= SUPER_CALL.len() && words[at - SUPER_CALL.len()..at] == SUPER_CALL;
                dot == "." && method && open == "(" && !through_super
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// A `subprocess.run(...)` whose own arguments name no `check`; `**options` may carry it.
#[must_use]
pub fn subprocess_run_check(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let words = tokens(visit.node);
            words.starts_with(&["subprocess".into(), ".".into(), "run".into(), "(".into()])
                && !names_check(&words[SUBPROCESS_RUN_TOKENS..])
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn names_check(arguments: &[String]) -> bool {
    let mut depth = 1_usize;
    for (at, word) in arguments.iter().enumerate() {
        match word.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return false;
                }
            }
            "check" | "**" if depth == 1 => {
                let argument_start = at == 0 || arguments[at - 1] == ",";
                let keyword = arguments.get(at + 1).is_some_and(|next| next == "=");
                if word == "**" || (argument_start && keyword) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
