//! The `;` after an `if` or a `match` that has a value: without it the value would be the value of the statement,
//! which the compiler rejects or returns. The semicolon changes nothing only where a branch is shown to be `()`.
use super::{Place, at_places, function_name, place};
use crate::domain::trees::{name, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The macros of the standard library and of `log` and `tracing` that expand to `()`.
const UNIT_MACROS: [&str; 14] = [
    "assert", "assert_eq", "assert_ne", "debug", "debug_assert", "debug_assert_eq", "debug_assert_ne", "eprint",
    "eprintln", "error", "info", "print", "println", "trace",
];

pub fn unnecessary_semicolon(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut returning = HashMap::new();
    collect_functions(root, &mut returning);
    let proof = Unit { returning };
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let conditional = node.child("expressionWithBlock");
        if node.kind == "expressionStatement" && !conditional.is_some_and(|one| proof.shown(one)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether every function of each name in the file returns nothing.
fn collect_functions(node: &SyntaxNode, found: &mut HashMap<String, bool>) {
    if node.kind == "function_"
        && let Some(name) = function_name(node)
    {
        *found.entry(name).or_insert(true) &= node.child("functionReturnType").is_none();
    }
    node.children.iter().for_each(|below| collect_functions(below, found));
}

struct Unit {
    returning: HashMap<String, bool>,
}

impl Unit {
    /// Whether the source shows that `node` has the value `()`. A branch that diverges shows nothing.
    fn shown(&self, node: &SyntaxNode) -> bool {
        if text(node) == "()" {
            return true;
        }
        match node.kind.as_str() {
            "ifExpression" => self.conditional(node),
            "matchExpression" => self.matching(node),
            "blockExpression" => self.block(node),
            "unsafeBlockExpression" => node.find_kind("blockExpression").is_some_and(|one| self.block(one)),
            "loopExpression" => node.find_kind("infiniteLoopExpression").is_none(),
            "macroInvocation" | "macroInvocationSemi" => {
                node.find_kind("simplePath").map(text).is_some_and(|path| {
                    UNIT_MACROS.contains(&path.rsplit("::").next().unwrap_or(&path))
                })
            }
            "expression" => self.expression(node),
            _ => matches!(node.children.as_slice(), [only] if self.shown(only)),
        }
    }

    /// An `if` without `else` is `()`; with one, both branches have one type, so either shows it.
    fn conditional(&self, node: &SyntaxNode) -> bool {
        !node.children.iter().any(|one| text(one) == "else")
            || node
                .children
                .iter()
                .filter(|one| matches!(one.kind.as_str(), "blockExpression" | "ifExpression"))
                .any(|one| self.shown(one))
    }

    /// Every arm has the type of the match, so one arm that shows `()` is enough.
    fn matching(&self, node: &SyntaxNode) -> bool {
        let Some(arms) = node.child("matchArms") else { return false };
        arms.children
            .iter()
            .filter(|one| matches!(one.kind.as_str(), "expression" | "matchArmExpression"))
            .any(|one| one.children.iter().filter(|part| text(part) != ",").any(|part| self.shown(part)) || self.expression(one))
    }

    fn block(&self, node: &SyntaxNode) -> bool {
        let Some(statements) = node.child("statements") else { return true };
        let Some(last) = statements.children.iter().next_back() else { return true };
        if last.kind != "statement" {
            return self.shown(last);
        }
        let written = text(last);
        let diverges = ["return", "break", "continue", "panic!", "unreachable!", "todo!", "unimplemented!"]
            .iter()
            .any(|one| written.starts_with(one));
        !diverges && (written.ends_with(';') || written.starts_with("let") || last.find_kind("expressionWithBlock").is_some_and(|one| self.shown(one)))
    }

    fn expression(&self, node: &SyntaxNode) -> bool {
        match node.children.as_slice() {
            [only] => self.shown(only),
            [open, close] => text(open) == "(" && text(close) == ")",
            [_, operator, _] if matches!(text(operator).as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "|=" | "&=" | "^=" | "<<=" | ">>=") => true,
            [_, operator, ..] if operator.kind == "compoundAssignOperator" => true,
            [callee, open, ..] if text(open) == "(" => self.returns_nothing(&text(callee)),
            [receiver, dot, segment, open, ..] if text(dot) == "." && text(open) == "(" => {
                text(receiver) == "self" && segment.find_kind("identifier").map(name).is_some_and(|one| self.returns_nothing(&one))
            }
            _ => false,
        }
    }

    fn returns_nothing(&self, function: &str) -> bool {
        let last = function.strip_prefix("self::").or_else(|| function.strip_prefix("Self::")).unwrap_or(function);
        self.returning.get(last).copied().unwrap_or(false)
    }
}
