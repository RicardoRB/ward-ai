//! A call whose result a test asserts to be false: `assertFalse(a.equals(b))`,
//! `assertTrue(!a.equals(b))`, `assertEquals(false, a.equals(b))` or
//! `assertThat(a.equals(b)).isFalse()`. The test states that the values are not equal, so a
//! comparison that can only give `false` is what it means to check.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";

/// Whether the value of `visit` is asserted to be false. The assertion is read by the name it is
/// invoked with, which is also known when its library is not on the class path.
pub(super) fn asserted_false(visit: &Visit) -> bool {
    let mut value = visit.node;
    let mut truth = false;
    for (index, parent) in visit.ancestors.iter().enumerate().rev() {
        match parent.children.as_slice() {
            [open, _, _] if parent.kind == "primary" && text(open) == "(" => {}
            [only] if only.kind == "primary" => {}
            [not, _] if text(not) == "!" => truth = !truth,
            _ if parent.kind == "expressionList" => {
                return argument_asserted(&visit.ancestors[..index], value, truth);
            }
            _ => return false,
        }
        value = parent;
    }
    false
}

/// Whether the call that takes `value` as an argument asserts it to be `truth`, the value the
/// comparison has when it is false.
fn argument_asserted(above: &[&SyntaxNode], value: &SyntaxNode, truth: bool) -> bool {
    let Some(at) = above.iter().rposition(|node| node.kind == EXPRESSION) else {
        return false;
    };
    let call = above[at];
    let arguments = call_arguments(call);
    let other = arguments
        .iter()
        .filter(|argument| argument.span != value.span)
        .find_map(|argument| boolean(argument));
    match invoked_name(call).as_str() {
        "assertFalse" => !truth,
        "assertTrue" => truth,
        "assertEquals" => other == Some(truth),
        "assertNotEquals" => other == Some(!truth),
        "assertThat" => arguments.len() == 1 && chain_asserts(&above[..at], call, truth),
        _ => false,
    }
}

/// The value of a boolean literal.
fn boolean(argument: &SyntaxNode) -> Option<bool> {
    let [primary] = argument.children.as_slice() else {
        return None;
    };
    match text(primary).as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Whether a later call of the chain that `subject` starts is `isFalse()`, or `isTrue()` of a
/// negated comparison.
fn chain_asserts(above: &[&SyntaxNode], subject: &SyntaxNode, truth: bool) -> bool {
    let wanted = if truth { "isTrue" } else { "isFalse" };
    let mut receiver = subject;
    for outer in above.iter().rev() {
        let starts = outer.kind == EXPRESSION
            && outer
                .children
                .first()
                .is_some_and(|first| first.span == receiver.span);
        if !starts {
            return false;
        }
        if invoked_name(outer) == wanted {
            return true;
        }
        receiver = outer;
    }
    false
}
