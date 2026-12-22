//! Where a test of a name may have narrowed it. The facts follow no flow and compute no narrowed
//! type, so a use that a test may guard is unknown, and every other use keeps the declared type.
//! The one narrowed type read is `never` (see `exhaustion`).

use super::{FUNCTION_KINDS, Typer};
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::{child, parts, text};
use crate::domain::syntax::always_holds;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, ReferenceAccess};

const IF: &str = "ifStatement";
const SEQUENCE: &str = "expressionSequence";
const STATEMENT: &str = "statement";
const TESTING_OPERATORS: [&str; 8] = ["&&", "||", "??", "===", "!==", "==", "!=", "instanceof"];
/// Where the condition and the branches sit among the parts of `if (c) a else b`.
const CONDITION_AT: usize = 2;
const THEN_AT: usize = 4;
const ELSE_AT: usize = 6;
/// Where the condition sits among the parts of `do body while (c)`.
const DO_CONDITION_AT: usize = 4;

impl<'t> Typer<'t> {
    /// The declared type of a name at `node`: unknown when a test may have narrowed it, `never`
    /// when tests have ruled out every member of it.
    pub(super) fn narrowed(&self, node: &'t SyntaxNode, binding: &Binding, declared: TsType) -> TsType {
        let narrowable = matches!(&declared, TsType::Union(_) | TsType::Named(_, _, Some(_)))
            || matches!(&declared, TsType::Named(name, _, _) if name == "unknown");
        if !narrowable {
            return declared;
        }
        if self.exhausted(node, binding, &declared) {
            return TsType::named("never");
        }
        if !matches!(&declared, TsType::Union(_)) && !matches!(&declared, TsType::Named(name, _, _) if name == "unknown") {
            return declared;
        }
        let tested = self.model.references_to(binding).any(|earlier| {
            earlier.span.start_offset() < node.span.start_offset()
                && self.model.nodes_at(&earlier.span).into_iter().any(|found| self.guards(found, node, binding))
        });
        if tested { TsType::Unknown } else { declared }
    }

    /// Whether `name` sits in a test whose outcome may hold where `later` is.
    fn guards(&self, name: &'t SyntaxNode, later: &SyntaxNode, binding: &Binding) -> bool {
        let mut current = name;
        let mut tested = false;
        while let Some(parent) = self.model.parent(current) {
            if FUNCTION_KINDS.contains(&parent.kind.as_str()) {
                return tested && contains(parent, later);
            }
            tested |= tests(parent, current);
            if tested && let Some(holds) = self.controlled(parent, current, (name, later), binding) {
                return holds;
            }
            // a plain statement: what it asserts or stores may hold afterwards, unless it leaves
            if tested && current.kind == STATEMENT {
                return contains(current, later) || !matches!(kind_of(current), "returnStatement" | "throwStatement");
            }
            current = parent;
        }
        tested
    }

    /// Whether the test `condition` of `parent` holds at `later`; `None` when `condition` is not
    /// what `parent` branches on.
    fn controlled(
        &self,
        parent: &'t SyntaxNode,
        condition: &'t SyntaxNode,
        (name, later): (&SyntaxNode, &SyntaxNode),
        binding: &Binding,
    ) -> Option<bool> {
        match parent.kind.as_str() {
            "iterationStatement" if condition.kind == SEQUENCE => Some(true),
            SINGLE if is_ternary_test(parent, condition) => Some(contains(parent, later)),
            IF if condition.kind == SEQUENCE => Some(self.after_if(parent, (name, later), binding)),
            _ => None,
        }
    }

    fn after_if(&self, statement: &'t SyntaxNode, (name, later): (&SyntaxNode, &SyntaxNode), binding: &Binding) -> bool {
        let inner = parts(statement);
        let Some(&condition) = inner.get(CONDITION_AT) else { return true };
        let (then, other) = (inner.get(THEN_AT).copied(), inner.get(ELSE_AT).copied());
        let holds = |outcome| self.outcome_narrows(condition, name, outcome);
        if contains(condition, later) {
            return true;
        }
        if then.is_some_and(|then| contains(then, later)) {
            return holds(true);
        }
        if other.is_some_and(|other| contains(other, later)) {
            return holds(false);
        }
        let leaves = |branch: Option<&SyntaxNode>| branch.is_some_and(|branch| self.leaves(branch, true));
        match (leaves(then), leaves(other)) {
            (true, true) => true,
            (true, false) => holds(false),
            (false, true) => holds(true),
            (false, false) => [then, other].into_iter().flatten().any(|branch| self.writes(branch, binding)),
        }
    }

    /// Whether `condition` having the given outcome says something about `name`. An equality with a
    /// value of a whole primitive type (`total === done`) says nothing when it is false.
    fn outcome_narrows(&self, condition: &'t SyntaxNode, name: &SyntaxNode, outcome: bool) -> bool {
        let [test] = parts(condition)[..] else { return true };
        let [left, operator, right] = parts(test)[..] else { return true };
        let equal = match text(operator).as_str() {
            "===" | "==" => true,
            "!==" | "!=" => false,
            _ => return true,
        };
        let other = match (left.span == name.span, right.span == name.span) {
            (true, false) => right,
            (false, true) => left,
            _ => return true,
        };
        let wide = matches!(&self.type_of(other), TsType::Named(kind, _, _) if matches!(kind.as_str(), "number" | "string" | "bigint"));
        outcome == equal || !wide
    }

    /// Whether `statement` never runs to its end. With `maybe`, a call that may return `never`
    /// counts too.
    pub(super) fn leaves(&self, statement: &'t SyntaxNode, maybe: bool) -> bool {
        let Some(&inner) = parts(statement).first() else { return false };
        match inner.kind.as_str() {
            "returnStatement" | "throwStatement" | "breakStatement" | "continueStatement" => true,
            "block" => statements(inner).into_iter().any(|each| self.leaves(each, maybe)),
            IF => {
                let inner = parts(inner);
                [THEN_AT, ELSE_AT].iter().all(|at| inner.get(*at).is_some_and(|branch| self.leaves(branch, maybe)))
            }
            "expressionStatement" if maybe => self.may_not_return(inner),
            "switchStatement" | "tryStatement" | "labelledStatement" | "iterationStatement" if maybe => jumps(inner) || endless(inner),
            _ => false,
        }
    }

    fn may_not_return(&self, statement: &'t SyntaxNode) -> bool {
        let call = child(statement, SEQUENCE).and_then(|sequence| parts(sequence).last().copied());
        call.filter(|call| child(call, "arguments").is_some()).is_some_and(|call| match self.type_of(call) {
            TsType::Unknown => true,
            TsType::Named(name, _, _) => name == "never",
            _ => false,
        })
    }

    fn writes(&self, branch: &SyntaxNode, binding: &Binding) -> bool {
        self.model.references_to(binding).any(|reference| {
            reference.access == ReferenceAccess::Write
                && reference.span.start_offset() >= branch.span.start_offset()
                && reference.span.end_offset() <= branch.span.end_offset()
        })
    }
}

fn contains(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    outer.span.start_offset() <= inner.span.start_offset() && inner.span.end_offset() <= outer.span.end_offset()
}

/// Whether `node` holds a jump of its own, outside the functions nested in it.
fn jumps(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "returnStatement" | "throwStatement" | "breakStatement" | "continueStatement")
        || (!FUNCTION_KINDS.contains(&node.kind.as_str()) && node.children.iter().any(jumps))
}

/// Whether a loop is written to run for ever: `while (true)`, `do ... while (true)` or a `for`
/// without a test.
fn endless(statement: &SyntaxNode) -> bool {
    let inner = parts(statement);
    let is_true = |at: usize| inner.get(at).is_some_and(|test| always_holds(test));
    match inner.first().map(|first| text(first)).as_deref() {
        Some("while") => is_true(CONDITION_AT),
        Some("do") => is_true(DO_CONDITION_AT),
        Some("for") => {
            let mut semicolons = (0..inner.len()).filter(|&at| text(inner[at]) == ";");
            let (first, second) = (semicolons.next(), semicolons.next());
            first.zip(second).is_some_and(|(first, second)| inner[first + 1..second].iter().all(|test| always_holds(test)))
        }
        _ => false,
    }
}

/// The kind of what a `statement` node holds.
fn kind_of(statement: &SyntaxNode) -> &str {
    parts(statement).first().map_or("", |inner| inner.kind.as_str())
}

/// The statements of a block or `case` clause.
pub(super) fn statements(container: &SyntaxNode) -> Vec<&SyntaxNode> {
    parts(container)
        .into_iter()
        .flat_map(|part| match part.kind.as_str() {
            STATEMENT => vec![part],
            "statementList" => statements(part),
            _ => Vec::new(),
        })
        .collect()
}

/// Whether `condition` is the test of `parent`, a `?:`.
fn is_ternary_test(parent: &SyntaxNode, condition: &SyntaxNode) -> bool {
    matches!(parts(parent).as_slice(), [test, question, _, colon, _]
        if text(question) == "?" && text(colon) == ":" && std::ptr::eq(*test, condition))
}

/// Whether `parent` tests `child`: the condition of an `if`, a loop or `?:`, an operand of a
/// logical operator or comparison, or the operand of `!` or `typeof`.
fn tests(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    let same = |other: &SyntaxNode| std::ptr::eq(other, child);
    match parent.kind.as_str() {
        IF | "iterationStatement" => child.kind == SEQUENCE,
        SINGLE => match parts(parent).as_slice() {
            [left, operator, right] if TESTING_OPERATORS.contains(&text(operator).as_str()) => same(left) || same(right),
            [operator, operand] if matches!(text(operator).as_str(), "!" | "typeof") => same(operand),
            _ => is_ternary_test(parent, child),
        },
        _ => false,
    }
}
