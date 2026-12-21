//! What a markup sink may take beyond literals: a name that holds a number, a boolean or a bigint
//! (by its declared type or by the `typeof` guard around the read), and the markup that an
//! element wrote back to itself.

use super::shapes::argument_values;
use super::syntax::{leaf_of, unwrap};
use super::values::{NodeSafeValues, SafeMode};
use crate::domain::syntax::{first_of, parts, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The types whose values hold no markup.
const NUMERIC_TYPES: [&str; 3] = ["number", "bigint", "boolean"];
const MARKUP_MEMBERS: [&str; 2] = [".innerHTML", ".outerHTML"];
const NUMBER_TESTS: [&str; 3] = ["Number.isFinite", "Number.isInteger", "Number.isSafeInteger"];
/// Parts of `target = value`.
const ASSIGNMENT_PARTS: usize = 3;
/// Parts of `left operator right`.
const BINARY_PARTS: usize = 3;
/// Parts of `test ? then : otherwise`: three operands and two operators.
const CONDITIONAL_PARTS: usize = 5;
/// Where the else operand sits in the parts of `test ? then : otherwise`.
const CONDITIONAL_ELSE_PART: usize = 4;
/// Parts of an `if (test) body` statement without `else`.
const IF_PARTS: usize = 5;
/// Where the body sits in the parts of an `if` statement.
const IF_THEN_PART: usize = 4;
/// Where the `else` body sits in the parts of an `if` statement.
const IF_ELSE_PART: usize = 6;
const EQUALITY: [&str; 2] = ["==", "==="];
const INEQUALITY: [&str; 2] = ["!=", "!=="];

/// Whether a written type is one whose values hold no markup.
pub(super) fn is_numeric_type(written: &str) -> bool {
    NUMERIC_TYPES.contains(&written)
}

impl NodeSafeValues<'_> {
    /// Whether the name read by `value` holds a number: its declaration is typed `number`,
    /// `bigint` or `boolean`, or the read sits where a `typeof` guard proves it so and no write
    /// inside the guarded part reaches it.
    pub(super) fn is_numeric_name(&self, value: &SyntaxNode) -> bool {
        let Some(root) = self.root.filter(|_| self.mode == SafeMode::Markup) else {
            return false;
        };
        let Some(facts) = self.flow.read_facts(value) else {
            return false;
        };
        declared_numeric(root, facts.declaration)
            || guarded(root, value, &text(value), &facts.writes)
    }

    /// Whether `sink`, an assignment to `el.innerHTML` or `el.outerHTML`, writes back what the
    /// same member of the same receiver text read: `el.innerHTML = el.innerHTML`, or a name that
    /// every reaching assignment gives `el.innerHTML`. A different element is not restored.
    pub(crate) fn restores_own_markup(&self, sink: &SyntaxNode, value: &SyntaxNode) -> bool {
        let inner = parts(sink);
        if inner.len() != ASSIGNMENT_PARTS || text(inner[1]) != "=" {
            return false;
        }
        let target = text(unwrap(inner[0]));
        if !MARKUP_MEMBERS.iter().any(|member| target.ends_with(member)) {
            return false;
        }
        let same = |node: &SyntaxNode| text(unwrap(node)) == target;
        if same(value) {
            return true;
        }
        let test = |node: &SyntaxNode, _: &mut _, _: usize| same(node);
        let name = unwrap(value);
        parts(name).len() == 1
            && self
                .flow
                .all_assigned(name, &mut HashSet::new(), 0, &test, false)
    }
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// Whether the declaration that starts at `declaration` is a parameter or variable written with
/// a numeric type.
fn declared_numeric(node: &SyntaxNode, declaration: Span) -> bool {
    if matches!(
        node.kind.as_str(),
        "requiredParameter" | "optionalParameter" | "variableDeclaration"
    ) {
        let inner = parts(node);
        let named = inner.first().and_then(|name| {
            leaf_of(name)
                .filter(|leaf| text(leaf) == text(name))
                .filter(|leaf| leaf.span.start_offset() == declaration.start_offset())
        });
        if named.is_some() {
            return first_of(&inner, "typeAnnotation").is_some_and(|annotation| {
                is_numeric_type(text(annotation).trim_start_matches(':'))
            });
        }
    }
    node.children
        .iter()
        .filter(|child| contains(child.span, declaration))
        .any(|child| declared_numeric(child, declaration))
}

/// Whether some enclosing `if`, conditional or `&&` of `read`, or an earlier exiting guard of its
/// block, proves `name` numeric at the read, with none of the `writes` that reach the read inside
/// the part the proof covers.
fn guarded(root: &SyntaxNode, read: &SyntaxNode, name: &str, writes: &[Span]) -> bool {
    let mut path = Vec::new();
    ancestors(root, read, &mut path);
    path.windows(2).any(|pair| {
        let covered = guarded_part(pair[0], pair[1], name).or_else(|| exited_before(pair[0], pair[1], name));
        covered.is_some_and(|(from, to)| {
            !writes
                .iter()
                .any(|write| from <= write.start_offset() && write.end_offset() <= to)
        })
    })
}

/// The nodes from `node` down to `read`.
fn ancestors<'t>(node: &'t SyntaxNode, read: &SyntaxNode, path: &mut Vec<&'t SyntaxNode>) {
    path.push(node);
    if node.span != read.span
        && let Some(child) = node
            .children
            .iter()
            .find(|child| contains(child.span, read.span))
    {
        ancestors(child, read, path);
    }
}

/// The offsets of the part of `parent` that holds `child` when `parent` proves `name` numeric there.
fn guarded_part(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> Option<(usize, usize)> {
    let inner = parts(parent);
    let at = |index: usize| {
        inner
            .get(index)
            .is_some_and(|part| std::ptr::eq(*part, child))
    };
    let proved = match parent.kind.as_str() {
        "ifStatement" => {
            (at(IF_THEN_PART) && proves(inner[2], name, true))
                || (at(IF_ELSE_PART) && proves(inner[2], name, false))
        }
        "singleExpression" if inner.len() == CONDITIONAL_PARTS && text(inner[1]) == "?" => {
            (at(2) && proves(inner[0], name, true))
                || (at(CONDITIONAL_ELSE_PART) && proves(inner[0], name, false))
        }
        "singleExpression" if inner.len() == BINARY_PARTS && text(inner[1]) == "&&" => {
            at(2) && proves(inner[0], name, true)
        }
        "singleExpression" if inner.len() == BINARY_PARTS && text(inner[1]) == "||" => {
            at(2) && proves(inner[0], name, false)
        }
        _ => false,
    };
    proved.then(|| (child.span.start_offset(), child.span.end_offset()))
}

/// The offsets after an earlier statement of the list `parent` that leaves the block unless `name`
/// is numeric, when `child` follows it: writes after that statement must not reach the read.
fn exited_before(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> Option<(usize, usize)> {
    if !matches!(parent.kind.as_str(), "statementList" | "sourceElements") {
        return None;
    }
    let siblings = parts(parent);
    let at = siblings.iter().position(|part| std::ptr::eq(*part, child))?;
    siblings[..at]
        .iter()
        .filter_map(|statement| if_of(statement))
        .find(|guard| exits_unless_numeric(guard, name))
        .map(|guard| (guard.span.end_offset(), usize::MAX))
}

/// The `if` statement a list element is, through its `statement` wrappers.
fn if_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "ifStatement" => Some(node),
        "sourceElement" | "statement" => parts(node).first().copied().and_then(if_of),
        _ => None,
    }
}

/// Whether the `if` has no `else`, leaves the block when its condition holds, and holds only
/// when `name` is not numeric.
fn exits_unless_numeric(guard: &SyntaxNode, name: &str) -> bool {
    let inner = parts(guard);
    inner.len() == IF_PARTS && exits(inner[IF_THEN_PART]) && proves(inner[2], name, false)
}

/// Whether a statement always returns, throws, continues or breaks.
fn exits(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "returnStatement" | "throwStatement" | "continueStatement" | "breakStatement" => true,
        "statement" | "sourceElement" => parts(node).first().is_some_and(|first| exits(first)),
        "block" => first_of(&parts(node), "statementList").is_some_and(exits),
        "statementList" => parts(node).last().is_some_and(|last| exits(last)),
        _ => false,
    }
}

/// Whether `condition`, being `truthy` or not, proves that `name` holds a number.
fn proves(condition: &SyntaxNode, name: &str, truthy: bool) -> bool {
    let condition = unwrap(condition);
    let inner = parts(condition);
    if inner.len() == 2 && text(inner[0]) == "!" {
        return proves(inner[1], name, !truthy);
    }
    if inner.len() == 2 {
        return truthy && number_test(inner, name);
    }
    if inner.len() != BINARY_PARTS {
        return false;
    }
    let operator = text(inner[1]);
    match operator.as_str() {
        "&&" => truthy && (proves(inner[0], name, true) || proves(inner[2], name, true)),
        "||" => !truthy && (proves(inner[0], name, false) || proves(inner[2], name, false)),
        _ if EQUALITY.contains(&operator.as_str()) => {
            truthy && typeof_check(inner[0], inner[2], name)
        }
        _ if INEQUALITY.contains(&operator.as_str()) => {
            !truthy && typeof_check(inner[0], inner[2], name)
        }
        _ => false,
    }
}

/// Whether the two sides are `typeof name` and the string of a numeric type, in either order.
fn typeof_check(left: &SyntaxNode, right: &SyntaxNode, name: &str) -> bool {
    typeof_of(left, name) && numeric_string(right) || typeof_of(right, name) && numeric_string(left)
}

fn typeof_of(side: &SyntaxNode, name: &str) -> bool {
    let inner = parts(unwrap(side));
    inner.len() == 2 && text(inner[0]) == "typeof" && text(unwrap(inner[1])) == name
}

fn numeric_string(side: &SyntaxNode) -> bool {
    let written = text(unwrap(side));
    written.len() > 2
        && matches!(written.as_bytes()[0], b'\'' | b'"')
        && is_numeric_type(&written[1..written.len() - 1])
}

/// Whether the call is `Number.isFinite(name)`, `Number.isInteger(name)` or
/// `Number.isSafeInteger(name)`, which hold only for a number. The global `isFinite` converts its
/// argument first and proves nothing.
fn number_test(call: Vec<&SyntaxNode>, name: &str) -> bool {
    if call[1].kind != "arguments" || !NUMBER_TESTS.contains(&text(call[0]).as_str()) {
        return false;
    }
    let arguments = argument_values(call[1]);
    arguments.len() == 1 && text(unwrap(arguments[0])) == name
}
