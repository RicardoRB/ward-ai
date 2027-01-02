//! Reports each call whose resolved target meets the criteria, by declared facts.
use crate::domain::checks::calls::call_exempt::Exempt;
use crate::domain::checks::scope::library_annotation;
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const BLOCK_STATEMENT: &str = "blockStatement";
const SEMICOLON: &str = "';'";
const RETURN: &str = "'return'";
const STATEMENT_PARTS: usize = 2;
/// The target, the operator and the value of an assignment.
const ASSIGNMENT_PARTS: usize = 3;
const MIN_SWITCH_DEPTH: usize = 2;
const MUST_BE_CLOSED: &str = "com.google.errorprone.annotations.MustBeClosed";

/// What a call must meet; an empty set or pattern places no limit.
pub struct Criteria {
    /// Types that declare the called method.
    pub declaring_types: BTreeSet<String>,
    /// Names of the called method.
    pub names: BTreeSet<String>,
    /// `type#param,param` lists of the called method.
    pub parameter_lists: BTreeSet<String>,
    /// Annotations of which the method has one.
    pub method_annotations: BTreeSet<String>,
    /// Annotations of which the declaring type has one.
    pub declaring_annotations: BTreeSet<String>,
    /// Types the receiver is or inherits.
    pub receiver_ancestors: BTreeSet<String>,
    /// A pattern found in the compact text of the call.
    pub text: JavaRegex,
    /// Whether the call must be a statement.
    pub ignored: bool,
    /// Whether the call must be outside a try-with-resources header and a return.
    pub outside_resource: bool,
    /// A shape of call that is left out although it meets the other criteria.
    pub exempt: Exempt,
}

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

/// The finder of a call-facts check.
pub fn finder(criteria: Criteria) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                types
                    .call_target(&visit.node.span)
                    .is_some_and(|target| meets(&criteria, visit, target, types))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn meets(c: &Criteria, visit: &Visit, target: &CallTarget, types: &UnitTypeFacts) -> bool {
    let call = visit.node;
    target_meets(c, target)
        && receiver_meets(c, call, types)
        && c.text.is_match(&text(call))
        && (!c.ignored || is_statement(call, visit))
        && (!c.outside_resource || outside_resource(visit))
        && !c.exempt.covers(visit, types)
}

fn target_meets(c: &Criteria, target: &CallTarget) -> bool {
    let owner = target.declaring_type.as_ref().map(|t| t.name.as_str());
    (c.declaring_types.is_empty() || owner.is_some_and(|o| c.declaring_types.contains(o)))
        && (c.names.is_empty() || c.names.contains(&target.name))
        && (c.parameter_lists.is_empty() || c.parameter_lists.contains(&parameter_list(target)))
        && shares(&c.method_annotations, &target.annotations)
        && shares(&c.declaring_annotations, &target.declaring_annotations)
}

fn parameter_list(target: &CallTarget) -> String {
    let owner = target
        .declaring_type
        .as_ref()
        .map_or("", |t| t.name.as_str());
    let parameters: Vec<String> = target.parameters.iter().map(|p| p.display()).collect();
    format!("{owner}#{}", parameters.join(","))
}

fn shares(wanted: &BTreeSet<String>, found: &[String]) -> bool {
    wanted.is_empty() || found.iter().any(|f| wanted.contains(f))
}

fn receiver_meets(c: &Criteria, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if c.receiver_ancestors.is_empty() {
        return true;
    }
    let Some(receiver) = call.children.first().filter(|p| p.kind == EXPRESSION) else {
        return false;
    };
    let mut known: BTreeSet<&str> = BTreeSet::new();
    if let Some(ty) = types.type_of(&receiver.span) {
        known.insert(ty.name.as_str());
    }
    if let Some(members) = types.members_of(&receiver.span) {
        known.extend(members.ancestors.iter().map(|a| a.name.as_str()));
    }
    known
        .iter()
        .any(|name| c.receiver_ancestors.contains(*name))
}

pub(crate) fn is_statement(call: &SyntaxNode, visit: &Visit) -> bool {
    let Some(parent) = visit.parent() else {
        return false;
    };
    parent.kind == STATEMENT
        && parent.children.len() == STATEMENT_PARTS
        && parent.children[0].span == call.span
        && parent.children[1].kind == SEMICOLON
        && !yields_switch_value(&visit.ancestors)
}

fn yields_switch_value(up: &[&SyntaxNode]) -> bool {
    let mut at = up.len().checked_sub(2);
    while let Some(index) = at.filter(|&i| up[i].kind == BLOCK_STATEMENT) {
        at = index.checked_sub(1);
    }
    at.is_some_and(|index| {
        index >= MIN_SWITCH_DEPTH
            && up[index].kind == "switchRuleOutcome"
            && up[index - 1].kind == "switchLabeledRule"
            && up[index - 2].kind == "switchExpression"
    })
}

fn outside_resource(visit: &Visit) -> bool {
    let in_resource = visit.ancestors.iter().any(|node| node.kind == "resource");
    let returned = visit
        .parent()
        .is_some_and(|p| p.kind == STATEMENT && p.children.iter().any(|c| c.kind == RETURN));
    !in_resource && !returned && !closed_in_finally(visit) && !passes_the_duty_on(visit)
}

/// Whether the call gives a local that the next statement, a `try`, closes in its `finally` block
/// without assigning it first.
fn closed_in_finally(visit: &Visit) -> bool {
    let Some(at) = visit.ancestors.iter().rposition(|a| a.kind == BLOCK_STATEMENT) else {
        return false;
    };
    let Some(name) = held_name(&visit.ancestors[at..], visit.node) else {
        return false;
    };
    let next = at.checked_sub(1).and_then(|block| {
        let siblings = &visit.ancestors[block].children;
        let own = siblings.iter().position(|s| s.span == visit.ancestors[at].span)?;
        siblings.get(own + 1)
    });
    next.filter(|n| n.kind == BLOCK_STATEMENT)
        .and_then(|n| n.children.first())
        .is_some_and(|statement| closes(statement, &name))
}

/// The local that the call is the value of, when the statement only declares or assigns it.
fn held_name(chain: &[&SyntaxNode], call: &SyntaxNode) -> Option<String> {
    let value = |node: &SyntaxNode| node.children.last().is_some_and(|c| c.span == call.span);
    match chain {
        [_, declaration, declarators, declarator, initializer]
            if declaration.kind == "localVariableDeclaration"
            && declarators.children.len() == 1
            && initializer.kind == "variableInitializer"
            && value(initializer) =>
        {
            declarator.children.first().map(text)
        }
        [_, declaration] if declaration.kind == "localVariableDeclaration" && value(declaration) => {
            declaration.children.iter().find(|c| c.kind == "identifier").map(text)
        }
        [_, statement, assignment]
            if statement.kind == STATEMENT
            && assignment.children.len() == ASSIGNMENT_PARTS
            && assignment.children[1].kind == "'='"
            && value(assignment) =>
        {
            Some(text(&assignment.children[0]))
        }
        _ => None,
    }
}

fn closes(statement: &SyntaxNode, name: &str) -> bool {
    let tried = statement.children.first().is_some_and(|c| c.kind == "'try'");
    let body = statement.children.iter().find(|c| c.kind == "block");
    let cleanup = statement
        .children
        .iter()
        .find(|c| c.kind == "finallyBlock")
        .and_then(|f| f.children.iter().find(|c| c.kind == "block"));
    tried
        && body.is_some_and(|b| !visits(b, &|k| k == EXPRESSION).iter().any(|v| assigns(v.node, name)))
        && cleanup.is_some_and(|b| {
            let close = format!("{name}.close();");
            b.children.iter().any(|c| c.kind == BLOCK_STATEMENT && text(c) == close)
        })
}

fn assigns(expression: &SyntaxNode, name: &str) -> bool {
    matches!(expression.children.as_slice(), [target, sign, _] if sign.kind == "'='" && text(target) == name)
}

/// Whether the call is the value of a lambda that implements a method of an interface of the file
/// with `@MustBeClosed`: the caller of that method has to close the resource.
fn passes_the_duty_on(visit: &Visit) -> bool {
    let [.., lambda, body] = visit.ancestors.as_slice() else {
        return false;
    };
    if body.kind != "lambdaBody" || lambda.kind != "lambdaExpression" {
        return false;
    }
    let Some(root) = visit.ancestors.first() else {
        return false;
    };
    let Some(written) = target_type(&visit.ancestors) else {
        return false;
    };
    visits(root, &|k| k == "interfaceDeclaration")
        .iter()
        .filter(|v| v.node.children.iter().any(|c| c.kind == "identifier" && text(c) == written))
        .flat_map(|v| visits(v.node, &|k| k == "interfaceBodyDeclaration"))
        .any(|member| {
            visits(member.node, &|k| k == "annotation").iter().any(|note| {
                text(note.node).ends_with("MustBeClosed")
                    && library_annotation(root, note.node, &[MUST_BE_CLOSED])
            }) && visits(member.node, &|k| k == "block").is_empty()
        })
}

/// The written type of the variable that the lambda initializes, or of the method that returns it.
fn target_type(ancestors: &[&SyntaxNode]) -> Option<String> {
    let above = &ancestors[..ancestors.len().checked_sub(2)?];
    let [.., holder, last] = above else {
        return None;
    };
    let typed = |node: &SyntaxNode| {
        node.children.iter().find(|c| matches!(c.kind.as_str(), "typeType" | "typeTypeOrVoid")).map(text)
    };
    match (holder.kind.as_str(), last.kind.as_str()) {
        ("variableDeclarator", "variableInitializer") | ("variableInitializer", "expression") => {
            above.iter().rev().find(|a| matches!(a.kind.as_str(), "localVariableDeclaration" | "fieldDeclaration")).and_then(|a| typed(a))
        }
        _ if holder.children.first().is_some_and(|c| c.kind == RETURN) => {
            above.iter().rev().find(|a| a.kind == "methodDeclaration").and_then(|a| typed(a))
        }
        _ => None,
    }
}
