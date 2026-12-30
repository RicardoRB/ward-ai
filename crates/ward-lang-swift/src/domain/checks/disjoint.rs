//! `swift-is-disjoint`: `a.intersection(b).isEmpty`, which `isDisjoint(with:)` writes. A rectangle has
//! no `isDisjoint`, so the rule is silent where the file shows that one of the two is one.
use super::nil_coalescing::named;
use super::nil_declarations::{Declarations, Read};
use super::trees::{child, compact, token};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const RECTANGLES: [&str; 2] = ["CGRect", "NSRect"];

/// The check of the rule.
pub struct IsDisjoint {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for IsDisjoint {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if !intersects(root) {
            return Vec::new();
        }
        let declarations = Declarations::of(root);
        declarations
            .expressions()
            .iter()
            .filter(|&&(expression, scope)| {
                let read = Read { scope, offset: expression.span.start_offset() };
                operands(expression).is_some_and(|sides| !sides.iter().any(|side| is_rectangle(&declarations, read, side)))
            })
            .map(|&(expression, _)| RuleMatch::at(expression.span, self.message.clone()))
            .collect()
    }
}

fn intersects(node: &SyntaxNode) -> bool {
    token(node) == Some("intersection") || node.children.iter().any(intersects)
}

/// The receiver and the argument of an `a.intersection(b).isEmpty` that `expression` holds, outside
/// any expression of its own.
fn operands(node: &SyntaxNode) -> Option<[&SyntaxNode; 2]> {
    sides(node).or_else(|| node.children.iter().filter(|child| child.kind != "expression").find_map(operands))
}

fn sides(node: &SyntaxNode) -> Option<[&SyntaxNode; 2]> {
    let call = selected(node, "isEmpty")?;
    let [callee, clause] = call.children.as_slice() else { return None };
    let receiver = selected(callee, "intersection")?;
    if clause.kind != "function_call_argument_clause" {
        return None;
    }
    let list = child(clause, "function_call_argument_list").unwrap_or(clause);
    let mut arguments = list.children.iter().filter(|part| part.kind == "function_call_argument");
    match (arguments.next(), arguments.next()) {
        (Some(argument), None) => Some([receiver, argument.children.last()?]),
        _ => None,
    }
}

/// The receiver of `receiver.member`.
fn selected<'a>(node: &'a SyntaxNode, member: &str) -> Option<&'a SyntaxNode> {
    match node.children.as_slice() {
        [receiver, dot, name] if token(dot) == Some(".") && compact(name) == member => Some(receiver),
        _ => None,
    }
}

/// A `frame` or `bounds`, a `CGRect(…)`, or a name declared as a rectangle.
fn is_rectangle(declarations: &Declarations<'_>, read: Read, side: &SyntaxNode) -> bool {
    let written = compact(side);
    let last = written.rsplit('.').next().unwrap_or_default();
    let made = RECTANGLES.iter().any(|type_| written.starts_with(&format!("{type_}(")));
    made || matches!(last, "frame" | "bounds")
        || named(side).is_some_and(|name| {
            declarations.written_types(name, read).into_iter().flatten().any(|type_| RECTANGLES.contains(&compact(type_).trim_end_matches(['?', '!'])))
        })
}
