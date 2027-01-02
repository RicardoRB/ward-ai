//! A chain of comparisons that pairs the same fields of two values, with one comparison that pairs a field with a
//! different one: `a.x < b.x && a.x < b.y`, where `a.y < b.y` was probably meant.
//!
//! shortcut: only a chain of `&&` or `||` whose comparisons all use one operator and name a field of a plain
//! variable on each side; upgrade when arithmetic chains such as a dot product are worth reading.
use super::Found;
use crate::domain::trees::{name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A comparison `left.field op right.field` of two plain variables.
struct Comparison<'a> {
    node: &'a SyntaxNode,
    operator: String,
    left: (String, String),
    right: (String, String),
}

/// A comparison in a chain that pairs a field with another one than its neighbours pair.
pub(crate) fn suspicious_operation_groupings(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    let Some(operator) = logical_operator(node) else {
        return node.children.iter().for_each(|c| visit(c, found));
    };
    let mut operands = Vec::new();
    flatten(node, operator, &mut operands);
    let comparisons = operands.iter().map(|operand| comparison(operand)).collect::<Option<Vec<_>>>();
    found.extend(comparisons.filter(|all| all.len() > 1).and_then(|all| odd_one(&all)));
    operands.iter().for_each(|operand| visit(operand, found));
}

fn logical_operator(node: &SyntaxNode) -> Option<&str> {
    match node.children.as_slice() {
        [_, operator, _] if node.kind == "expression" && matches!(operator.kind.as_str(), "'&&'" | "'||'") => {
            Some(operator.kind.as_str())
        }
        _ => None,
    }
}

fn flatten<'a>(node: &'a SyntaxNode, operator: &str, out: &mut Vec<&'a SyntaxNode>) {
    if logical_operator(node) == Some(operator) {
        flatten(&node.children[0], operator, out);
        flatten(&node.children[2], operator, out);
    } else {
        out.push(node);
    }
}

fn comparison(node: &SyntaxNode) -> Option<Comparison<'_>> {
    let [left, operator, right] = node.children.as_slice() else { return None };
    (operator.kind == "comparisonOperator").then_some(())?;
    Some(Comparison { node, operator: text(operator), left: field_of(left)?, right: field_of(right)? })
}

/// The variable and the field of `variable.field`.
fn field_of(node: &SyntaxNode) -> Option<(String, String)> {
    let [owner, dot, field] = node.children.as_slice() else { return None };
    let plain = owner.kind == "expression" && owner.children.len() == 1 && owner.children[0].kind == "pathExpression";
    let variable = text(owner);
    (plain && dot.kind == "'.'" && field.kind == "identifier" && variable.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| (variable, name(field)))
}

/// The comparison whose fields differ when every other comparison pairs one field of the left value with the same
/// field of the right value, and one of its two fields is a field of those pairs.
fn odd_one(chain: &[Comparison<'_>]) -> Option<Found> {
    let (odd, paired): (Vec<_>, Vec<_>) = chain.iter().partition(|c| c.left.1 != c.right.1);
    let [odd] = odd[..] else { return None };
    let same_values = paired.iter().all(|c| {
        c.operator == odd.operator && c.left.0 == odd.left.0 && c.right.0 == odd.right.0
    });
    let known = |field: &str| paired.iter().any(|c| c.left.1 == field);
    let one_known = known(&odd.left.1) != known(&odd.right.1);
    (same_values && one_known && odd.left.0 != odd.right.0).then(|| Found::sure(odd.node.span))
}
