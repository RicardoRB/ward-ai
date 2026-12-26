//! What a method may talk to besides its class and parameters. The elements of the collections the
//! class holds: the variable of a loop over a field, a parameter of a lambda over a field, and a
//! local read from a field with `get`. And the objects the method made: a local that is only given
//! results of `new`, of a static factory, of `build()` or of `clone()`.
use super::jnodes::{field_names, kid, members_of, name};
use super::support::{all_descendants, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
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

/// Whether `value`, used at `visit`, is a local whose every value the method made itself.
pub(super) fn is_made_here(visit: &Visit<'_>, value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = text(value);
    visit
        .ancestors
        .iter()
        .rev()
        .take_while(|ancestor| ancestor.kind != "classBody")
        .find_map(|ancestor| made_in(ancestor, &written, visit.node, types))
        .unwrap_or(false)
}

/// Whether the variable that `scope` itself declares before `used` only holds objects made here,
/// none when `scope` declares no such variable.
fn made_in(scope: &SyntaxNode, variable: &str, used: &SyntaxNode, types: &UnitTypeFacts) -> Option<bool> {
    let declared = scope
        .children
        .iter()
        .filter(|part| matches!(part.kind.as_str(), "blockStatement" | "resourceSpecification" | "formalParameters" | "lambdaParameters" | "forControl"))
        .filter(|part| part.span.start_offset() < used.span.start_offset())
        .flat_map(declarations)
        .find(|(name, _)| name == variable)?;
    let assigned = all_descendants(scope).into_iter().filter_map(|node| match node.children.as_slice() {
        [target, operator, value] if operator.kind == "'='" && target.kind == EXPRESSION && text(target) == variable => Some(value),
        _ => None,
    });
    let mut values = declared.1.into_iter().chain(assigned).peekable();
    Some(values.peek().is_some() && values.all(|value| is_made(value, types)))
}

/// The variables that a statement, a parameter list or a loop header declares, with their first
/// value. A parameter and a loop variable have none.
fn declarations(part: &SyntaxNode) -> Vec<(String, Option<&SyntaxNode>)> {
    let holder = if part.kind == "blockStatement" { kid(part, "localVariableDeclaration") } else { Some(part) };
    holder
        .map(all_descendants)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|node| match node.kind.as_str() {
            "variableDeclarator" => {
                let value = kid(node, "variableInitializer").and_then(|initial| kid(initial, EXPRESSION));
                Some((kid(node, "variableDeclaratorId").map(name)?, value))
            }
            "resource" => Some((name(kid(node, "variableDeclaratorId").unwrap_or(node)), kid(node, EXPRESSION))),
            "formalParameter" | "enhancedForControl" => Some((kid(node, "variableDeclaratorId").map(name)?, None)),
            "lambdaParameters" => None,
            "identifier" if part.kind == "lambdaParameters" => Some((text(node), None)),
            _ => None,
        })
        .collect()
}

/// Whether the expression makes the object it gives: `new`, a static factory, `build()` or `clone()`.
fn is_made(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    kid(value, "creator").is_some()
        || types.call_target(&value.span).is_some_and(|target| target.is_static || (matches!(target.name.as_str(), "build" | "clone") && target.parameters.is_empty()))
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
    let [receiver, _, called] = call.children.as_slice() else { return false };
    called.kind == METHOD_CALL
        && rooted_at(receiver, fields)
        && descendants(called, "lambdaParameters")
            .into_iter()
            .any(|parameters| all_descendants(parameters).into_iter().any(|leaf| leaf.kind == "identifier" && text(leaf) == variable))
}

/// `T variable = field.get(i);` earlier in the block.
fn reads_element(block: &SyntaxNode, variable: &str, fields: &[String]) -> bool {
    descendants(block, "variableDeclarator").into_iter().any(|declarator| {
        kid(declarator, "variableDeclaratorId").map(name).as_deref() == Some(variable)
            && kid(declarator, "variableInitializer")
                .and_then(|initial| kid(initial, EXPRESSION))
                .is_some_and(|read| reads_from(read, fields))
    })
}

/// `field.get(i)`.
fn reads_from(expression: &SyntaxNode, fields: &[String]) -> bool {
    matches!(expression.children.as_slice(), [receiver, _, called]
        if called.kind == METHOD_CALL && name(called) == ELEMENT_READ && rooted_at(receiver, fields))
}

/// Whether a chain of calls starts at a field: `field...` or `this.field...`.
fn rooted_at(expression: &SyntaxNode, fields: &[String]) -> bool {
    match expression.children.as_slice() {
        [this, _, member] if this.kind == EXPRESSION && text(this) == THIS => fields.contains(&text(member)),
        [receiver, _, _] if receiver.kind == EXPRESSION => rooted_at(receiver, fields),
        _ => fields.contains(&text(expression)),
    }
}
