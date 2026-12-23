//! What a simple name in a method refers to: a local variable or parameter in scope there, or
//! something its owner holds, such as a field.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The name an expression consists of, when it is nothing but a simple name.
pub(super) fn bare_name(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [identifier] if identifier.kind == "identifier" => Some(text(identifier)),
            _ => None,
        },
        _ => None,
    }
}

/// What a name that is declared around its use is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Declared {
    Local,
    Parameter,
}

/// What `name`, used at `node` below `ancestors`, is declared as by a method, constructor or
/// lambda around it; none when it is not, or a field of a class in between shadows it.
pub(super) fn declared(
    ancestors: &[&SyntaxNode],
    node: &SyntaxNode,
    name: &str,
) -> Option<Declared> {
    let mut inner = node;
    for &outer in ancestors.iter().rev() {
        if outer.kind == "classBody" && declares_field(outer, name) {
            return None;
        }
        if declared_by(outer, inner).iter().any(|found| found == name) {
            let parameters = ["methodDeclaration", "constructorDeclaration", "lambdaExpression"];
            let parameter = parameters.contains(&outer.kind.as_str());
            return Some(if parameter { Declared::Parameter } else { Declared::Local });
        }
        inner = outer;
    }
    None
}

/// The names `outer` brings into the scope of its child `inner`.
fn declared_by(outer: &SyntaxNode, inner: &SyntaxNode) -> Vec<String> {
    match outer.kind.as_str() {
        "block" | "switchBlockStatementGroup" => declared_before(outer, inner),
        "statement" => outer.children.iter().flat_map(header_names).collect(),
        "catchClause" => child(outer, "identifier").map(text).into_iter().collect(),
        "methodDeclaration" | "constructorDeclaration" => {
            child(outer, "formalParameters").map(ids).unwrap_or_default()
        }
        "lambdaExpression" => child(outer, "lambdaParameters")
            .map(lambda_names)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The local variables the statements of a block declare before `inner`.
fn declared_before(block: &SyntaxNode, inner: &SyntaxNode) -> Vec<String> {
    block
        .children
        .iter()
        .take_while(|c| !std::ptr::eq(*c, inner))
        .filter(|c| c.kind == "blockStatement")
        .filter_map(|c| child(c, "localVariableDeclaration"))
        .flat_map(local_names)
        .collect()
}

/// The names a `for` control or the resources of a `try` declare.
fn header_names(part: &SyntaxNode) -> Vec<String> {
    match part.kind.as_str() {
        "forControl" => visits(part, &|kind| {
            matches!(kind, "localVariableDeclaration" | "enhancedForControl")
        })
        .into_iter()
        .flat_map(|visit| local_names(visit.node))
        .collect(),
        "resourceSpecification" => visits(part, &|kind| kind == "resource")
            .into_iter()
            .flat_map(|visit| local_names(visit.node))
            .collect(),
        _ => Vec::new(),
    }
}

/// The names of one declaration: its declarators, or the name a `var` declaration writes.
fn local_names(declaration: &SyntaxNode) -> Vec<String> {
    let declarators = child(declaration, "variableDeclarators")
        .into_iter()
        .flat_map(|list| list.children.iter());
    declarators
        .chain(std::iter::once(declaration))
        .filter_map(|holder| {
            child(holder, "variableDeclaratorId")
                .and_then(|id| child(id, "identifier"))
                .or_else(|| child(holder, "identifier"))
        })
        .map(text)
        .collect()
}

fn lambda_names(parameters: &SyntaxNode) -> Vec<String> {
    let untyped = parameters.children.iter().filter(|c| c.kind == "identifier");
    untyped.map(text).chain(ids(parameters)).collect()
}

/// The names of the `variableDeclaratorId`s below `node`.
fn ids(node: &SyntaxNode) -> Vec<String> {
    visits(node, &|kind| kind == "variableDeclaratorId")
        .into_iter()
        .filter_map(|visit| child(visit.node, "identifier"))
        .map(text)
        .collect()
}

/// Whether the class body declares the field itself, not one of its member classes.
fn declares_field(body: &SyntaxNode, name: &str) -> bool {
    body.children
        .iter()
        .filter_map(|member| child(member, "memberDeclaration"))
        .filter_map(|member| child(member, "fieldDeclaration"))
        .flat_map(local_names)
        .any(|found| found == name)
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}
