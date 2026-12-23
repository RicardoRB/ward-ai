//! The type of a name after tests of it. The facts follow no flow: a use has the members that the
//! tests over it keep (see `tests_over` and `compare`), and where a test may hold that cannot be
//! read, it is unknown.

use super::compare::Comparison;
use super::filter::add;
use super::tests_over::Test;
use super::{FUNCTION_KINDS, Typer};
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::{child, parts, text, unquote};
use crate::domain::syntax::always_holds;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, NameReference, ReferenceAccess};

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
    /// The type of a name at `node`: what the tests that hold there keep of its declared type, and
    /// unknown when a test may have narrowed it in a way that cannot be read.
    pub(super) fn narrowed(&self, node: &'t SyntaxNode, binding: &Binding, declared: TsType) -> TsType {
        // `any` too: `instanceof` and a type predicate narrow it
        let named = matches!(&declared, TsType::Named(name, _, reference) if reference.is_some() || matches!(name.as_str(), "unknown" | "any"));
        if !named && !matches!(&declared, TsType::Union(_)) {
            return declared;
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
        self.model
            .references_to(binding)
            .filter(|earlier| earlier.span.start_offset() < node.span.start_offset())
            .filter_map(|earlier| self.model.nodes_at(&earlier.span).into_iter().find(|found| self.guards(found, node, binding)))
            .filter(move |found| !any || self.narrows_any(found))
    }

    /// Whether the test that `name` sits in can narrow `any`: `typeof name`, `name instanceof C`,
    /// `name.constructor`, and a call that is given the name and may be a type predicate.
    fn narrows_any(&self, name: &'t SyntaxNode) -> bool {
        let mut current = name;
        while let Some(parent) = self.model.parent(current) {
            if parent.kind == "arguments" {
                return self.model.parent(parent).is_none_or(|call| self.may_be_predicate(call));
            }
            let first = |part: &SyntaxNode| std::ptr::eq(part, current);
            match parts(parent).as_slice() {
                [_] => {}
                [open, _, _] if text(open) == "(" => {}
                _ if matches!(parent.kind.as_str(), "argument" | "argumentList" | SEQUENCE) => {}
                [operator, _] => return text(operator) == "typeof" && !self.compares_with_wide_kind(parent),
                [left, operator, right] if first(left) => {
                    return text(operator) == "instanceof" || (text(operator).ends_with('.') && text(right) == "constructor");
                }
                _ => return false,
            }
            current = parent;
        }
        false
    }

    /// Whether `typeof name` is compared with a kind that `any` stays `any` for.
    fn compares_with_wide_kind(&self, type_of: &SyntaxNode) -> bool {
        let compared = self.model.parent(type_of).map(parts).unwrap_or_default();
        compared.len() == 3 && compared.iter().any(|part| matches!(unquote(&text(part)).as_str(), "function" | "object"))
    }

    /// The type that the tests over `node` leave, when every test of the name is one of them, each
    /// can be read and the name is never written.
    fn computed(&self, node: &'t SyntaxNode, binding: &'t Binding, declared: &TsType) -> Option<TsType> {
        let assigned = self.model.references_to(binding).any(|reference| {
            reference.access == ReferenceAccess::Write && reference.span != binding.declaration
        });
        if assigned {
            return None;
        }
        let all = self.expand(declared, 0);
        let tests = self.tests_over(node);
        let mut kept = all.clone();
        for test in &tests {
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
            (false, false) => [then, other].into_iter().flatten().any(|branch| writes(self.model.references_to(binding), branch)),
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

/// Whether one of the references writes the name inside `branch`.
fn writes<'a>(mut references: impl Iterator<Item = &'a NameReference>, branch: &SyntaxNode) -> bool {
    references.any(|reference| reference.access == ReferenceAccess::Write && contains_span(branch, &reference.span))
}

fn contains_span(outer: &SyntaxNode, inner: &Span) -> bool {
    outer.span.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.span.end_offset()
}

fn contains(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    contains_span(outer, &inner.span)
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
