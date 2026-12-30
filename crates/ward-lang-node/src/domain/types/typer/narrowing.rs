//! The type of a name after tests of it. The facts follow no flow: a use has the members that the
//! tests over it keep (see `tests_over` and `compare`), and where a test may hold that cannot be
//! read, it is unknown.

use super::compare::Comparison;
use super::filter::add;
use super::tests_over::Test;
use super::{FUNCTION_KINDS, Typer};
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::{child, parts, text};
use crate::domain::types::unit::UnitModel;
use crate::domain::syntax::always_holds;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, NameReference, ReferenceAccess};

const IF: &str = "ifStatement";
pub(super) const SEQUENCE: &str = "expressionSequence";
const STATEMENT: &str = "statement";
const TESTING_OPERATORS: [&str; 8] = ["&&", "||", "??", "===", "!==", "==", "!=", "instanceof"];
/// Where the condition and the branches sit among the parts of `if (c) a else b`.
const CONDITION_AT: usize = 2;
const THEN_AT: usize = 4;
const ELSE_AT: usize = 6;
/// Where the condition sits among the parts of `do body while (c)`.
const DO_CONDITION_AT: usize = 4;

impl<'t> Typer<'t> {
    /// The type of a name at `node`: what the tests that hold there keep of its declared type, and
    /// unknown when a test may have narrowed it in a way that cannot be read.
    pub(super) fn narrowed(&self, node: &'t SyntaxNode, binding: &Binding, declared: TsType) -> TsType {
        // `any` too: `instanceof` and a type predicate narrow it
        let named = matches!(&declared, TsType::Named(name, _, reference) if reference.is_some() || matches!(name.as_str(), "unknown" | "any"));
        if !named && !matches!(&declared, TsType::Union(_)) {
            return declared;
        }
        let any = declared.name() == Some("any");
        if any && self.model.uses_of(binding).assigned()
            && let Some(assigned) = self.after_assignment(node, binding)
        {
            return assigned;
        }
        if let Some(computed) = self.computed(node, binding, &declared) {
            return computed;
        }
        // a name of one type, such as an interface, stays that type whatever is tested
        if self.expand(&declared, 0).len() < 2 && !matches!(declared.name(), Some("unknown" | "any")) {
            return declared;
        }
        let tested = self.earlier_tests(node, binding, &declared).next().is_some();
        if tested { TsType::Unknown } else { declared }
    }

    /// The references to the name before `node` that test it for what holds there.
    fn earlier_tests(&self, node: &'t SyntaxNode, binding: &'t Binding, declared: &TsType) -> impl Iterator<Item = &'t SyntaxNode> {
        let any = declared.name() == Some("any");
        // only a use that is part of a test can guard, so the others are left out once
        let testing = self.model.uses_of(binding).testing(|reference| self.model.nodes_at(&reference.span).iter().any(|found| in_a_test(self.model, found)));
        testing
            .filter(move |earlier| earlier.span.start_offset() < node.span.start_offset())
            .filter_map(|earlier| self.model.nodes_at(&earlier.span).iter().copied().find(|found| self.guards(found, node, binding)))
            .filter(move |found| !any || self.narrows_any(found))
    }

    /// The type that the tests over `node` leave, when every test of the name is one of them, each
    /// can be read and the name is never written.
    fn computed(&self, node: &'t SyntaxNode, binding: &'t Binding, declared: &TsType) -> Option<TsType> {
        // a declared `any` stays `any` whatever is assigned to it, so only a test after the last
        // assignment narrows it, which `after_assignment` has settled
        if self.model.uses_of(binding).assigned() && declared.name() != Some("any") {
            return None;
        }
        let all = self.expand(declared, 0);
        let tests = self.tests_over(node);
        // a test that an assignment undid is left out, so the later ones read `any`
        let assigned = if declared.name() == Some("any") && self.model.uses_of(binding).assigned() {
            self.assigned_before(node, binding)
        } else {
            0
        };
        let mut kept = all.clone();
        let holds = |test: &&Test<'t>| {
            let (Test::Condition(condition, _) | Test::Cases(condition, ..)) = test;
            condition.span.end_offset() > assigned
        };
        for test in tests.iter().filter(holds) {
            kept = match test {
                Test::Condition(condition, outcome) => self.keep(kept, condition, *outcome, binding)?,
                Test::Cases(subject, values, equal) => self.cases(kept, (subject, values), *equal, binding)?,
            };
        }
        let read = |tested: &SyntaxNode| {
            tests.iter().any(|test| match test {
                Test::Condition(condition, _) => contains(condition, tested),
                Test::Cases(subject, ..) => contains(subject, tested),
            })
        };
        if !self.earlier_tests(node, binding, declared).all(read) {
            return None;
        }
        // the facts have no type for some of the members of an enum
        left(declared, &all, kept).filter(|left| !self.has_enum(declared, 0) || left.print() == declared.print() || left.name() == Some("never"))
    }

    /// The members that are, or with a false `equal` are not, one of the `case` values.
    fn cases(
        &self,
        members: Vec<TsType>,
        (subject, values): (&'t SyntaxNode, &[&'t SyntaxNode]),
        equal: bool,
        binding: &Binding,
    ) -> Option<Vec<TsType>> {
        if !self.mentions(subject, binding) {
            return Some(members);
        }
        let comparison = Comparison { equal, loose: false };
        let mut kept = if equal { Vec::new() } else { members.clone() };
        for &value in values {
            if equal {
                add(&mut kept, self.compared(members.clone(), (subject, value), comparison, binding)?);
            } else {
                kept = self.compared(kept, (subject, value), comparison, binding)?;
            }
        }
        Some(kept)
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
            (false, false) => [then, other].into_iter().flatten().any(|branch| writes(self.model.uses_of(binding).within(&branch.span))),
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
            "expressionStatement" => self.call_return(inner).is_some_and(|ty| match ty {
                TsType::Unknown => maybe,
                TsType::Named(name, _, _) => name == "never",
                _ => false,
            }),
            "switchStatement" | "tryStatement" | "labelledStatement" | "iterationStatement" if maybe => jumps(inner) || endless(inner),
            _ => false,
        }
    }

    /// What the call that `statement` makes returns.
    fn call_return(&self, statement: &'t SyntaxNode) -> Option<TsType> {
        let call = child(statement, SEQUENCE).and_then(|sequence| parts(sequence).last().copied())?;
        child(call, "arguments").is_some().then(|| self.type_of(call))
    }
}

/// The type of the members `kept` of `all`.
fn left(declared: &TsType, all: &[TsType], mut kept: Vec<TsType>) -> Option<TsType> {
    if kept.is_empty() {
        return Some(TsType::named("never"));
    }
    if kept.len() == all.len() && kept.iter().zip(all).all(|(kept, all)| kept.print() == all.print()) {
        return Some(declared.clone());
    }
    Some(if kept.len() == 1 { kept.remove(0) } else { TsType::Union(kept) })
}

/// Whether `name` or a node above it, up to its function, is what its parent tests. A name
/// that is not guards nothing, wherever the later use is.
fn in_a_test(model: &UnitModel<'_>, name: &SyntaxNode) -> bool {
    let mut current = name;
    while let Some(parent) = model.parent(current) {
        if FUNCTION_KINDS.contains(&parent.kind.as_str()) {
            return false;
        }
        if tests(parent, current) {
            return true;
        }
        current = parent;
    }
    false
}

/// Whether one of the references writes the name.
fn writes<'a>(mut references: impl Iterator<Item = &'a NameReference>) -> bool {
    references.any(|reference| reference.access == ReferenceAccess::Write)
}

fn contains_span(outer: &SyntaxNode, inner: &Span) -> bool {
    outer.span.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.span.end_offset()
}

pub(super) fn contains(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    contains_span(outer, &inner.span)
}

/// Whether `node` holds a jump of its own, outside the functions nested in it.
pub(super) fn jumps(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "returnStatement" | "throwStatement" | "breakStatement" | "continueStatement")
        || (!FUNCTION_KINDS.contains(&node.kind.as_str()) && node.children.iter().any(jumps))
}

/// Whether a loop is written to run for ever: `while (true)`, `do ... while (true)` or a `for`
/// without a test.
pub(super) fn endless(statement: &SyntaxNode) -> bool {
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
pub(super) fn kind_of(statement: &SyntaxNode) -> &str {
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
        IF => child.kind == SEQUENCE,
        // what `for (x of v)` and `for (x in v)` go through is no test
        "iterationStatement" => child.kind == SEQUENCE && !parts(parent).iter().any(|part| matches!(text(part).as_str(), "of" | "in")),
        SINGLE => match parts(parent).as_slice() {
            [left, operator, right] if TESTING_OPERATORS.contains(&text(operator).as_str()) => same(left) || same(right),
            [operator, operand] if matches!(text(operator).as_str(), "!" | "typeof") => same(operand),
            _ => is_ternary_test(parent, child),
        },
        _ => false,
    }
}
