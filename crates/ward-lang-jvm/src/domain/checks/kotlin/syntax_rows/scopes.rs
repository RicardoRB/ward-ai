//! How the Kotlin syntax tree nests declarations: what a node declares or binds, the members of a
//! class and the receiver that an extension or a lambda has.
use super::callee::{class_body, class_parameters, declarations, values};
use super::collections::type_name;
use super::{child, has_token, operand};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The nodes that declare a class or an object, whose members a call inside it sees.
pub(super) const CLASS_LIKE: [&str; 5] =
    ["classDeclaration", "objectDeclaration", "companionObject", "objectLiteral", "enumEntry"];

pub(super) fn package_of(root: &SyntaxNode) -> String {
    visits(root, &|kind| kind == "packageHeader")
        .first()
        .and_then(|header| child(header.node, "identifier").or_else(|| child(header.node, "simpleIdentifier")))
        .map(text)
        .unwrap_or_default()
}

pub(super) fn imports_of(root: &SyntaxNode) -> Vec<(String, String)> {
    visits(root, &|kind| kind == "importHeader")
        .into_iter()
        .filter(|visit| !has_token(visit.node, "*"))
        .filter_map(|visit| {
            let path = child(visit.node, "identifier").or_else(|| child(visit.node, "simpleIdentifier")).map(text)?;
            let alias = child(visit.node, "importAlias").and_then(|a| child(a, "simpleIdentifier")).map(text);
            let simple = alias.unwrap_or_else(|| path.rsplit('.').next().unwrap_or_default().to_owned());
            Some((simple, path))
        })
        .collect()
}

/// Whether `node` or a node below it declares a variable or parameter `name`.
pub(super) fn declares_under(node: &SyntaxNode, name: &str) -> bool {
    let named = |holder: &SyntaxNode| child(holder, "simpleIdentifier").is_some_and(|n| text(n) == name);
    named(node) && matches!(node.kind.as_str(), "variableDeclaration" | "parameter")
        || node.children.iter().filter(|c| c.kind != "expression").any(|c| declares_under(c, name))
}

/// Whether the parameters, loop variables or caught exception that `node` declares hold `name`.
pub(super) fn binds(node: &SyntaxNode, name: &str) -> bool {
    let holds = |kinds: &[&str]| {
        node.children.iter().filter(|c| kinds.contains(&c.kind.as_str())).any(|c| declares_under(c, name))
    };
    match node.kind.as_str() {
        "functionDeclaration" | "secondaryConstructor" => holds(&["functionValueParameters"]),
        "functionLiteral" => holds(&["lambdaParameters"]),
        "forExpression" => holds(&["variableDeclaration", "multiVariableDeclaration"]),
        "catchBlock" => child(node, "simpleIdentifier").is_some_and(|n| text(n) == name),
        _ => false,
    }
}

/// The declaration of the variable `name` that `node` itself holds: a parameter, or a local,
/// class or top-level property.
pub(super) fn declaration_in<'n>(node: &'n SyntaxNode, name: &str) -> Option<&'n SyntaxNode> {
    let found = |holder: &'n SyntaxNode| holder_of(holder, name);
    let inside = |kinds: &[&str]| node.children.iter().filter(|c| kinds.contains(&c.kind.as_str())).find_map(found);
    let property = |d: &'n SyntaxNode| (d.kind == "propertyDeclaration").then(|| found(d)).flatten();
    match node.kind.as_str() {
        "functionDeclaration" | "secondaryConstructor" => inside(&["functionValueParameters"]),
        "functionLiteral" => inside(&["lambdaParameters"]),
        "forExpression" => inside(&["variableDeclaration", "multiVariableDeclaration"]),
        "statements" => declarations(node).find_map(property),
        "kotlinFile" => declarations_of_file(node).find_map(property),
        kind if CLASS_LIKE.contains(&kind) => class_parameters(node)
            .into_iter()
            .find_map(found)
            .or_else(|| members(node).find_map(property)),
        _ => None,
    }
}

/// The node at or below `node`, outside expressions, that declares the variable `name`.
pub(super) fn holder_of<'n>(node: &'n SyntaxNode, name: &str) -> Option<&'n SyntaxNode> {
    let named = matches!(node.kind.as_str(), "variableDeclaration" | "parameter" | "classParameter")
        && child(node, "simpleIdentifier").is_some_and(|n| text(n) == name);
    if named {
        return Some(node);
    }
    node.children.iter().filter(|c| c.kind != "expression").find_map(|c| holder_of(c, name))
}

/// The name of a written type that names a class, as `List` in `List<Int>?`; a function type names
/// none.
pub(super) fn plain_type(node: &SyntaxNode) -> Option<String> {
    match node.kind.as_str() {
        "userType" | "simpleUserType" => type_name(node),
        "type" | "typeReference" | "nullableType" | "parenthesizedType" => node.children.iter().find_map(plain_type),
        _ => None,
    }
}

/// What a function or property is an extension of.
pub(super) enum Extension<'a> {
    /// It is not an extension.
    Not,
    /// An extension whose receiver type is not found.
    Unread,
    /// An extension of the written type.
    Of(&'a SyntaxNode),
}

/// The type of the receiver of an extension function or property, when `node` is one.
pub(super) fn extension_receiver(node: &SyntaxNode) -> Extension<'_> {
    let Some(dot) = node.children.iter().position(|c| text(c) == ".") else { return Extension::Not };
    node.children[..dot].last().map_or(Extension::Unread, Extension::Of)
}

/// The receiver that a lambda gets from the call it is written in.
pub(super) enum Given<'a> {
    /// `with(x) { }`, `x.apply { }` or `x.run { }` on an expression `x`.
    Expression(&'a SyntaxNode),
    /// A receiver form whose receiver is not one expression.
    Unknown,
}

/// The receiver of the lambda `above` ends in, for the functions whose lambda has one: `with`,
/// `apply` and `run`.
pub(super) fn lambda_receiver<'a>(lambda: &SyntaxNode, above: &[&'a SyntaxNode]) -> Option<Given<'a>> {
    let between = |node: &SyntaxNode| {
        node.children.len() == 1 || matches!(node.kind.as_str(), "valueArguments" | "valueArgument" | "annotatedLambda")
    };
    let at = above.iter().rposition(|node| node.kind == "callSuffix")?;
    if !above[at + 1..].iter().all(|node| between(node)) {
        return None;
    }
    let [around @ .., call, _operation] = &above[..at] else { return None };
    let name = text(operand(call.children.first()?));
    let qualified = around.last().is_some_and(|parent| parent.kind == "postfixUnaryOperation");
    match (name.as_str(), qualified) {
        ("with", false) => {
            let first = values(above[at]).next()?.children.first()?;
            let is_lambda = visits(first, &|kind| kind == "functionLiteral").iter().any(|v| std::ptr::eq(v.node, lambda));
            (!is_lambda).then_some(Given::Expression(first))
        }
        ("apply" | "run", true) => Some(outer_receiver(above, around.len() - 1).map_or(Given::Unknown, Given::Expression)),
        _ => None,
    }
}

/// The receiver of the member call below the operation `above[at]`, when it is a single expression.
pub(super) fn outer_receiver<'a>(above: &[&'a SyntaxNode], at: usize) -> Option<&'a SyntaxNode> {
    let outer = above.get(at.checked_sub(1)?)?;
    let first = outer.children.get(1).is_some_and(|second| std::ptr::eq(second, above[at]));
    outer.children.first().filter(|_| first)
}

/// The type written for `name` by the nearest declaration around `ancestors`. `None` when that
/// declaration writes none, and when a supertype may declare the name.
pub(super) fn declared_type(name: &str, ancestors: &[&SyntaxNode]) -> Option<String> {
    for node in ancestors.iter().rev() {
        if let Some(holder) = declaration_in(node, name) {
            return holder.children.iter().find(|c| c.kind == "type").and_then(plain_type);
        }
        if CLASS_LIKE.contains(&node.kind.as_str()) && !supertypes(node).is_empty() {
            return None;
        }
    }
    None
}

pub(super) fn declarations_of_file(root: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> + Clone {
    root.children.iter().filter(|c| c.kind == "topLevelObject").flat_map(declarations).collect::<Vec<_>>().into_iter()
}

/// The declarations of a class body and of its companion object.
pub(super) fn members(class: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> + Clone {
    let own: Vec<&SyntaxNode> = class_body(class).flat_map(declarations).collect();
    let companions: Vec<&SyntaxNode> = own
        .iter()
        .filter(|d| d.kind == "companionObject")
        .flat_map(|companion| class_body(companion).flat_map(declarations))
        .collect();
    own.into_iter().chain(companions)
}

/// Whether a call on the name of `class` reaches its members: an object, or a class with a
/// companion.
pub(super) fn holds_statics(class: &SyntaxNode) -> bool {
    class.kind == "objectDeclaration" || class_body(class).flat_map(declarations).any(|d| d.kind == "companionObject")
}

/// The class around `ancestors` that `this` names, when no lambda or extension changes it.
pub(super) fn enclosing_class<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|node| {
            CLASS_LIKE.contains(&node.kind.as_str())
                || node.kind == "functionLiteral"
                || (node.kind == "functionDeclaration" && !matches!(extension_receiver(node), Extension::Not))
        })
        .filter(|node| CLASS_LIKE.contains(&node.kind.as_str()))
        .copied()
}

/// The simple names of the supertypes `class` writes; `None` for one that is not a named type.
pub(super) fn supertypes(class: &SyntaxNode) -> Vec<Option<String>> {
    let direct = |node: &SyntaxNode| -> Vec<Option<String>> {
        node.children.iter().filter(|c| c.kind == "delegationSpecifier").map(type_name).collect()
    };
    class
        .children
        .iter()
        .flat_map(|part| match part.kind.as_str() {
            "delegationSpecifiers" => direct(part),
            "delegationSpecifier" | "constructorInvocation" | "explicitDelegation" | "userType" => vec![type_name(part)],
            _ => Vec::new(),
        })
        .collect()
}
