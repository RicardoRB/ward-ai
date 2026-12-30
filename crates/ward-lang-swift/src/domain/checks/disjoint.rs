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
                operands(expression).is_some_and(|sides| !rectangles(root, &declarations, read, sides))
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

/// The written types of the properties named `name`.
fn property_types(node: &SyntaxNode, name: &str, found: &mut Vec<String>) {
    let declared = match node.kind.as_str() {
        "pattern_initializer" => child(node, "pattern").filter(|pattern| child(pattern, "identifier_pattern").is_some_and(|n| compact(n) == name)),
        "variable_declaration" => child(node, "variable_name").is_some_and(|n| compact(n) == name).then_some(node),
        _ => None,
    };
    found.extend(declared.and_then(|d| child(d, "type_annotation")).and_then(|a| child(a, "type_")).map(compact));
    node.children.iter().for_each(|child| property_types(child, name, found));
}

/// Whether one side is a `CGRect(…)` or declared as a rectangle, or is named `frame` or `bounds`
/// while no side is declared as anything else.
fn rectangles(root: &SyntaxNode, declarations: &Declarations<'_>, read: Read, sides: [&SyntaxNode; 2]) -> bool {
    let mut other_type = false;
    let mut named_as_one = false;
    for side in sides {
        let written = compact(side);
        if RECTANGLES.iter().any(|type_| written.starts_with(&format!("{type_}("))) {
            return true;
        }
        let mut types: Vec<String> = named(side)
            .map(|name| declarations.written_types(name, read))
            .into_iter()
            .flatten()
            .flatten()
            .map(compact)
            .collect();
        // `shelf.bounds`: what the file declares a property of that name as
        if types.is_empty()
            && let Some((_, member)) = written.rsplit_once('.')
        {
            property_types(root, member, &mut types);
        }
        for type_ in types {
            if RECTANGLES.contains(&type_.trim_end_matches(['?', '!'])) {
                return true;
            }
            other_type = true;
        }
        named_as_one |= matches!(written.rsplit('.').next(), Some("frame" | "bounds"));
    }
    named_as_one && !other_type
}
