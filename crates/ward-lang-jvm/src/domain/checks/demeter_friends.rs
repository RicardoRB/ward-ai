//! The elements of the collections a class holds, which a method of the class may talk to: the
//! variable of a loop over a field, a parameter of a lambda over a field, and a local read from a
//! field with `get`.
use super::jnodes::{field_names, kid, members_of, name};
use super::support::{all_descendants, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const FIELD: &str = "fieldDeclaration";
const THIS: &str = "this";
const ELEMENT_READ: &str = "get";

/// Whether `value`, used at `visit`, is a variable bound to an element of an own field.
pub(super) fn is_own_element(visit: &Visit<'_>, value: &SyntaxNode) -> bool {
    let written = text(value);
    let fields: Vec<String> = own_fields(visit);
    !fields.is_empty() && visit.ancestors.iter().rev().any(|ancestor| binds(ancestor, &written, &fields))
}

fn own_fields(visit: &Visit<'_>) -> Vec<String> {
    visit
        .ancestors
        .iter()
        .filter(|a| matches!(a.kind.as_str(), "classDeclaration" | "enumDeclaration"))
        .flat_map(|class| members_of(class))
        .filter(|member| member.node.kind == FIELD)
        .flat_map(|member| field_names(member.node))
        .collect()
}

fn binds(ancestor: &SyntaxNode, variable: &str, fields: &[String]) -> bool {
    match ancestor.kind.as_str() {
        "statement" => loops_over(ancestor, variable, fields),
        EXPRESSION => passes_elements(ancestor, variable, fields),
        "block" => reads_element(ancestor, variable, fields),
        _ => false,
    }
}

/// `for (T variable : field) ...`.
fn loops_over(statement: &SyntaxNode, variable: &str, fields: &[String]) -> bool {
    let Some(control) = kid(statement, "forControl").and_then(|c| kid(c, "enhancedForControl")) else { return false };
    let bound = kid(control, "variableDeclaratorId").map(name);
    bound.as_deref() == Some(variable) && kid(control, EXPRESSION).is_some_and(|over| rooted_at(over, fields))
}

/// `field.stream().map(variable -> ...)` and `field.forEach(variable -> ...)`.
fn passes_elements(call: &SyntaxNode, variable: &str, fields: &[String]) -> bool {
    let chain = call.children.len() == 3 && call.children[2].kind == METHOD_CALL;
    chain
        && rooted_at(&call.children[0], fields)
        && descendants(&call.children[2], "lambdaParameters")
            .into_iter()
            .any(|parameters| all_descendants(parameters).into_iter().any(|leaf| leaf.kind == "identifier" && text(leaf) == variable))
}

/// `T variable = field.get(i);` earlier in the block.
fn reads_element(block: &SyntaxNode, variable: &str, fields: &[String]) -> bool {
    descendants(block, "variableDeclarator").into_iter().any(|declarator| {
        kid(declarator, "variableDeclaratorId").map(name).as_deref() == Some(variable)
            && kid(declarator, "variableInitializer")
                .and_then(|initial| kid(initial, EXPRESSION))
                .is_some_and(|read| is_element_read(read) && rooted_at(&read.children[0], fields))
    })
}

fn is_element_read(expression: &SyntaxNode) -> bool {
    expression.children.len() == 3 && expression.children[2].kind == METHOD_CALL && name(&expression.children[2]) == ELEMENT_READ
}

/// Whether a chain of calls starts at a field: `field...` or `this.field...`.
fn rooted_at(expression: &SyntaxNode, fields: &[String]) -> bool {
    let parts = &expression.children;
    if parts.len() == 3 && parts[0].kind == EXPRESSION {
        return if text(&parts[0]) == THIS { fields.contains(&text(&parts[2])) } else { rooted_at(&parts[0], fields) };
    }
    fields.contains(&text(expression))
}
