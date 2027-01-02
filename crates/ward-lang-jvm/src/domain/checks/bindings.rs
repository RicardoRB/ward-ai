//! What declares a simple name where it is used: a parameter, a local variable with its
//! initializer and whether it keeps it, or a field.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const PRIMARY: &str = "primary";
const IDENTIFIER: &str = "identifier";
const BLOCK_STATEMENT: &str = "blockStatement";
const LOCAL: &str = "localVariableDeclaration";
const DECLARATOR_ID: &str = "variableDeclaratorId";
const INCREMENTS: [&str; 2] = ["'++'", "'--'"];

/// What a simple name stands for.
pub enum Binding<'a> {
    /// A local variable or resource of `scope`, with the expression that gives its first value.
    Local {
        value: Option<&'a SyntaxNode>,
        scope: &'a SyntaxNode,
    },
    /// A parameter of a method, a constructor or a lambda, a caught exception or a loop variable.
    Parameter,
    /// A field of an enclosing type.
    Field,
}

/// The name of an expression that is nothing but a simple name.
pub fn plain_name(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [primary] if expression.kind == EXPRESSION && primary.kind == PRIMARY => {
            primary.children.first().filter(|c| c.kind == IDENTIFIER).map(text)
        }
        _ => None,
    }
}

/// The expression inside any parentheses and casts.
pub fn unwrapped(expression: &SyntaxNode) -> &SyntaxNode {
    let inner = match expression.children.as_slice() {
        [primary] if primary.kind == PRIMARY => parenthesized(primary),
        [open, .., close, operand] if open.kind == "'('" && close.kind == "')'" => Some(operand),
        _ => None,
    };
    inner.map_or(expression, unwrapped)
}

fn parenthesized(primary: &SyntaxNode) -> Option<&SyntaxNode> {
    match primary.children.as_slice() {
        [open, inner, _] if open.kind == "'('" => Some(inner),
        _ => None,
    }
}

/// The declaration that `name` refers to at the place of `visit`, if this file declares it.
pub fn resolve<'a>(visit: &Visit<'a>, name: &str) -> Option<Binding<'a>> {
    let at = visit.node.span.start_offset();
    visit
        .ancestors
        .iter()
        .rev()
        .find_map(|node| declared_by(node, name, at))
}

fn declared_by<'a>(node: &'a SyntaxNode, name: &str, at: usize) -> Option<Binding<'a>> {
    match node.kind.as_str() {
        "block" | "switchBlockStatementGroup" | "switchRuleOutcome" => in_block(node, name, at),
        "statement" => in_statement(node, name),
        "catchClause" => named(node, name).then_some(Binding::Parameter),
        "lambdaExpression" => lambda_parameter(node, name),
        "methodDeclaration" | "constructorDeclaration" => formal_parameter(node, name),
        "classBody" | "enumBodyDeclarations" => field(node, name),
        _ => None,
    }
}

fn named(node: &SyntaxNode, name: &str) -> bool {
    kids(node, IDENTIFIER).into_iter().any(|id| text(id) == name)
}

fn in_block<'a>(block: &'a SyntaxNode, name: &str, at: usize) -> Option<Binding<'a>> {
    kids(block, BLOCK_STATEMENT)
        .into_iter()
        .filter(|statement| statement.span.start_offset() < at)
        .filter_map(|statement| statement.child(LOCAL))
        .find_map(|local| local_of(local, name))
        .map(|Given { value }| Binding::Local { value, scope: block })
}

/// A declaration of a name with the value it gives, if any.
struct Given<'a> {
    value: Option<&'a SyntaxNode>,
}

/// What the declaration gives `name`, when it declares it.
fn local_of<'a>(declaration: &'a SyntaxNode, name: &str) -> Option<Given<'a>> {
    if named(declaration, name) {
        return Some(Given { value: declaration.child(EXPRESSION) });
    }
    if let Some(id) = declaration.child(DECLARATOR_ID) {
        return named(id, name).then(|| Given { value: declaration.child(EXPRESSION) });
    }
    declaration.child("variableDeclarators")
        .into_iter()
        .flat_map(|list| kids(list, "variableDeclarator"))
        .find(|one| one.child(DECLARATOR_ID).is_some_and(|id| named(id, name)))
        .map(|one| Given {
            value: one.child("variableInitializer").and_then(|v| v.child(EXPRESSION)),
        })
}

/// A resource of a `try`, or a variable of a `for`.
fn in_statement<'a>(statement: &'a SyntaxNode, name: &str) -> Option<Binding<'a>> {
    let resources = statement.child("resourceSpecification").and_then(|s| s.child("resources"));
    let resource = resources
        .into_iter()
        .flat_map(|list| kids(list, "resource"))
        .find_map(|one| local_of(one, name));
    if let Some(Given { value }) = resource {
        return Some(Binding::Local { value, scope: statement });
    }
    let control = statement.child("forControl")?;
    if let Some(each) = control.child("enhancedForControl") {
        let id = each.child(DECLARATOR_ID)?;
        return named(id, name).then_some(Binding::Parameter);
    }
    let local = control.child("forInit")?.child(LOCAL)?;
    local_of(local, name).map(|Given { value }| Binding::Local { value, scope: statement })
}

fn lambda_parameter<'a>(lambda: &'a SyntaxNode, name: &str) -> Option<Binding<'a>> {
    let parameters = lambda.child("lambdaParameters")?;
    let declares = named(parameters, name)
        || all_descendants(parameters)
            .into_iter()
            .any(|n| n.kind == DECLARATOR_ID && named(n, name));
    declares.then_some(Binding::Parameter)
}

fn formal_parameter<'a>(callable: &'a SyntaxNode, name: &str) -> Option<Binding<'a>> {
    let parameters = callable.child("formalParameters")?;
    all_descendants(parameters)
        .into_iter()
        .any(|n| n.kind == DECLARATOR_ID && named(n, name))
        .then_some(Binding::Parameter)
}

fn field<'a>(body: &'a SyntaxNode, name: &str) -> Option<Binding<'a>> {
    kids(body, "classBodyDeclaration")
        .into_iter()
        .filter_map(|member| member.child("memberDeclaration"))
        .filter_map(|holder| holder.child("fieldDeclaration"))
        .any(|field| local_of(field, name).is_some())
        .then_some(Binding::Field)
}

/// Whether something below `scope` gives `name` a value again.
pub fn reassigned(scope: &SyntaxNode, name: &str) -> bool {
    all_descendants(scope)
        .into_iter()
        .filter_map(written)
        .any(|target| plain_name(target).as_deref() == Some(name))
}

/// [`reassigned`] for a local or parameter: an inner class cannot write one of the enclosing
/// method, so what its body assigns is another variable.
pub fn local_reassigned(scope: &SyntaxNode, name: &str) -> bool {
    written(scope).is_some_and(|target| plain_name(target).as_deref() == Some(name))
        || scope
            .children
            .iter()
            .filter(|child| child.kind != "classBody")
            .any(|child| local_reassigned(child, name))
}

/// The expression a node writes to: the left side of an assignment or the operand of `++`.
fn written(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_assignment(node) {
        return node.children.first();
    }
    let [first, second] = node.children.as_slice() else {
        return None;
    };
    if INCREMENTS.contains(&first.kind.as_str()) {
        return Some(second);
    }
    INCREMENTS.contains(&second.kind.as_str()).then_some(first)
}

/// The value of an expression that names a local which never gets another one, with the local's
/// scope.
pub fn local_value<'a>(
    visit: &Visit<'a>,
    expression: &SyntaxNode,
) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let name = plain_name(expression)?;
    match resolve(visit, &name)? {
        Binding::Local {
            value: Some(value),
            scope,
        } if !reassigned(scope, &name) => Some((value, scope)),
        _ => None,
    }
}

/// Like [`value_of`], but a local may get another value later: it must still hold its first one
/// at `visit`, so no write stands before that place or in a loop around it.
pub fn value_at<'a>(visit: &Visit<'a>, expression: &'a SyntaxNode) -> &'a SyntaxNode {
    let Some(name) = plain_name(expression) else {
        return expression;
    };
    match resolve(visit, &name) {
        Some(Binding::Local {
            value: Some(value),
            scope,
        }) if !written_before(visit, scope, &name) => value,
        _ => expression,
    }
}

fn written_before(visit: &Visit, scope: &SyntaxNode, name: &str) -> bool {
    let end = visit.node.span.start_offset();
    let around = visit
        .ancestors
        .iter()
        .skip_while(|node| node.span != scope.span)
        .skip(1)
        .find(|node| is_loop(node));
    all_descendants(scope)
        .into_iter()
        .filter_map(written)
        .filter(|target| plain_name(target).as_deref() == Some(name))
        .map(|target| target.span.start_offset())
        .any(|at| {
            at < end
                || around.is_some_and(|l| (l.span.start_offset()..l.span.end_offset()).contains(&at))
        })
}

pub fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == "statement"
        && node
            .children
            .first()
            .is_some_and(|c| matches!(c.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// The expression itself, or the value of the once-assigned local it names.
pub fn value_of<'a>(visit: &Visit<'a>, expression: &'a SyntaxNode) -> &'a SyntaxNode {
    local_value(visit, expression).map_or(expression, |(value, _)| value)
}

/// Every place below `scope` that reads the simple name, with its ancestors below `scope`.
pub fn uses<'a>(scope: &'a SyntaxNode, name: &str) -> Vec<Visit<'a>> {
    visits(scope, &|kind| kind == EXPRESSION)
        .into_iter()
        .filter(|v| plain_name(v.node).as_deref() == Some(name))
        .collect()
}
