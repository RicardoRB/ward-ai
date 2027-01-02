//! `==` that decides nothing by itself: an identity shortcut before the same operands are compared
//! by content, and a comparison reached only when one operand is known to be `null`.
use crate::domain::checks::dominance::{dominated, leaves, member_start, written_targets};
use crate::domain::checks::equality::identity_content::content_compared;
use crate::domain::checks::jnodes::flat;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
/// The parts of an `if` that has no `else`.
const IF_PARTS: usize = 5;
/// Where the walk for the statements that follow an `if` stops.
const BODY_END: [&str; 3] = ["methodBody", "lambdaBody", "classBodyDeclaration"];

/// The expression without the parentheses around it.
pub(super) fn strip(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [open, inner, _] if text(open) == "(" => strip(inner),
            _ => expression,
        },
        _ => expression,
    }
}

/// The expression without the parentheses and casts around it.
pub(super) fn uncast(expression: &SyntaxNode) -> &SyntaxNode {
    let bare = strip(expression);
    match bare.children.as_slice() {
        [open, ty, _, operand] if text(open) == "(" && ty.kind == "typeType" => uncast(operand),
        _ => bare,
    }
}

/// The operands of the `==` or `!=` a visit stands at, without parentheses and casts, and whether
/// it is `==`.
pub(super) fn operands<'a>(visit: &Visit<'a>) -> Option<(&'a SyntaxNode, &'a SyntaxNode, bool)> {
    let [left, operator, right] = visit.node.children.as_slice() else {
        return None;
    };
    let equal = match text(operator).as_str() {
        "==" => true,
        "!=" => false,
        _ => return None,
    };
    Some((uncast(left), uncast(right), equal))
}

/// Whether the comparison is only reached when one of its operands is `null`, so it asks whether
/// the other one is `null` too.
pub(crate) fn only_when_null(visit: &Visit) -> bool {
    let Some((left, right, _)) = operands(visit) else {
        return false;
    };
    let names = [flat(left), flat(right)];
    let Some(start) = member_start(&visit.ancestors) else {
        return false;
    };
    let written = written_targets(visit.ancestors[start])
        .into_iter()
        .any(|(target, _)| names.contains(&flat(target)));
    !written
        && dominated(&visit.ancestors, visit.node, &|condition, truth| {
            is_null_test(condition, truth, &names)
        })
}

/// Whether `condition` having the value `truth` means that one of `names` is `null`.
fn is_null_test(condition: &SyntaxNode, truth: bool, names: &[String; 2]) -> bool {
    let [left, operator, right] = condition.children.as_slice() else {
        return false;
    };
    let null_is = match text(operator).as_str() {
        "==" => truth,
        "!=" => !truth,
        _ => return false,
    };
    let is_null = |side: &SyntaxNode| flat(strip(side)) == "null";
    let named = |side: &SyntaxNode| names.contains(&flat(uncast(side)));
    null_is && ((is_null(left) && named(right)) || (named(left) && is_null(right)))
}

/// Where a comparison stands: the `||` or `&&` chain it is an operand of, and what follows it
/// there.
struct Chain<'a, 'v> {
    top: &'a SyntaxNode,
    above: &'v [&'a SyntaxNode],
    rest: Vec<&'a SyntaxNode>,
}

/// Climbs from the comparison over parentheses and over the operator `joins`.
fn chain<'a, 'v>(visit: &'v Visit<'a>, joins: &str) -> Chain<'a, 'v> {
    let mut found = Chain { top: visit.node, above: &visit.ancestors, rest: Vec::new() };
    loop {
        match found.above {
            [rest @ .., whole, primary]
                if primary.kind == "primary" && whole.kind == EXPRESSION =>
            {
                found.top = whole;
                found.above = rest;
            }
            [rest @ .., parent] if parent.kind == EXPRESSION => {
                let [left, operator, right] = parent.children.as_slice() else {
                    return found;
                };
                if text(operator) != joins {
                    return found;
                }
                if left.span == found.top.span {
                    found.rest.push(right);
                }
                found.top = parent;
                found.above = rest;
            }
            _ => return found,
        }
    }
}

/// Whether `statement` is an `if` without `else` with `condition` whose branch leaves.
fn leaving_if(statement: &SyntaxNode, condition: &SyntaxNode) -> bool {
    let parts = &statement.children;
    statement.kind == STATEMENT
        && parts.len() == IF_PARTS
        && text(&parts[0]) == "if"
        && parts[2].span == condition.span
        && leaves(&parts[4])
}

/// The statements that follow the one at the end of `above`, in its block and in the blocks
/// around it, up to the body of the method.
fn following<'a>(statement: &'a SyntaxNode, above: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    let mut inner = statement;
    for outer in above.iter().rev() {
        if BODY_END.contains(&outer.kind.as_str()) {
            break;
        }
        if outer.kind == "block" {
            let after = outer
                .children
                .iter()
                .skip_while(|child| child.span != inner.span)
                .skip(1);
            found.extend(after);
        }
        inner = outer;
    }
    found
}

/// Whether the comparison is a shortcut: identity answers at once, and what follows compares the
/// same operands by content.
pub(crate) fn shortcut_before_content(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some((left, right, equal)) = operands(visit) else {
        return false;
    };
    let mut found = chain(visit, if equal { "||" } else { "&&" });
    if let [above @ .., statement] = found.above
        && equal
        && leaving_if(statement, found.top)
    {
        found.rest.extend(following(statement, above));
    }
    !found.rest.is_empty() && content_compared(visit, [left, right], &found.rest, types)
}

/// The nodes of `rest` and everything under them, in the order of the source.
pub(super) fn every_node<'a>(rest: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    let mut found: Vec<_> = rest
        .iter()
        .flat_map(|node| std::iter::once(*node).chain(all_descendants(node)))
        .collect();
    found.sort_by_key(|node| node.span.start_offset());
    found
}
