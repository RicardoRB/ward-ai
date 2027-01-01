//! What a name used as a value stands for: the nearest declaration of it that the code sees, and
//! what that declaration says of its type.
use super::callee::class_parameters;
use super::visibility::File;
use super::scopes::{
    CLASS_LIKE, Extension, extension_receiver, lambda_receiver, supertypes,
};
use super::{child, has_token};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// What the nearest declaration of a name says.
pub(super) enum Variable<'a> {
    /// No declaration of the file that the use sees has the name.
    Absent,
    /// A declaration that does not say the type, or a supertype that may declare the name.
    Unread,
    /// A declaration with this written type.
    Typed(&'a SyntaxNode),
    /// A `val` without a written type, set from this expression.
    SetFrom(&'a SyntaxNode),
}

/// The use of a name.
#[derive(Clone, Copy)]
struct Use<'n> {
    name: &'n str,
    /// Where it starts.
    at: usize,
}

/// What `used`, a `simpleIdentifier` inside `ancestors`, stands for, and how many of the
/// `ancestors` surround its declaration.
pub(super) fn variable<'a>(file: &File<'a>, used: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> (Variable<'a>, usize) {
    let name = text(used);
    let used = Use { name: &name, at: used.span.start_offset() };
    for (depth, node) in ancestors.iter().enumerate().rev() {
        let in_function = ancestors[depth..].iter().any(|a| a.kind == "functionDeclaration");
        if let Some(found) = in_scope(file, node, used, in_function) {
            // A member of an implicit receiver wins over a property of a class or of the file.
            let property = node.kind == "kotlinFile" || CLASS_LIKE.contains(&node.kind.as_str());
            let hidden = property && implicit_receiver_below(ancestors, depth + 1);
            return (if hidden { Variable::Unread } else { found }, depth + 1);
        }
    }
    (Variable::Absent, 0)
}

/// Whether one of the `ancestors` from `depth` on gives the code an implicit receiver: an
/// extension, or the lambda of `with`, `apply` or `run`.
fn implicit_receiver_below(ancestors: &[&SyntaxNode], depth: usize) -> bool {
    ancestors.iter().enumerate().skip(depth).any(|(at, node)| match node.kind.as_str() {
        "functionLiteral" => lambda_receiver(node, &ancestors[..at]).is_some(),
        "functionDeclaration" | "propertyDeclaration" => !matches!(extension_receiver(node), Extension::Not),
        _ => false,
    })
}

/// What one enclosing node declares under the name, if anything.
fn in_scope<'a>(file: &File<'a>, node: &'a SyntaxNode, used: Use<'_>, in_function: bool) -> Option<Variable<'a>> {
    match node.kind.as_str() {
        "functionDeclaration" | "secondaryConstructor" => parameter(node, &["functionValueParameters"], used),
        "functionLiteral" => parameter(node, &["lambdaParameters"], used),
        "forExpression" => parameter(node, &["variableDeclaration", "multiVariableDeclaration"], used),
        "catchBlock" => caught(node, used),
        "setter" => sets(node, used).then_some(Variable::Unread),
        "whenExpression" => subject_declares(node, used).then_some(Variable::Unread),
        "statements" => file
            .block_table(node)
            .properties(used.name)
            .iter()
            .rev()
            .filter(|declaration| declaration.span.end_offset() <= used.at)
            .find_map(|declaration| property(declaration, used)),
        "kotlinFile" => file.file_table().properties(used.name).iter().find_map(|declaration| property(declaration, used)),
        kind if CLASS_LIKE.contains(&kind) => in_class(file, node, used, in_function),
        _ => None,
    }
}

/// The node at or below `node`, outside expressions, that declares the variable.
fn holder_of<'a>(node: &'a SyntaxNode, used: Use<'_>) -> Option<&'a SyntaxNode> {
    let named = matches!(node.kind.as_str(), "variableDeclaration" | "parameter" | "classParameter")
        && child(node, "simpleIdentifier").is_some_and(|n| text(n) == used.name);
    if named {
        return Some(node);
    }
    node.children.iter().filter(|c| c.kind != "expression").find_map(|c| holder_of(c, used))
}

fn typed(holder: &SyntaxNode) -> Variable<'_> {
    child(holder, "type").map_or(Variable::Unread, Variable::Typed)
}

/// The parameter or loop variable that the children `kinds` of `node` declare.
fn parameter<'a>(node: &'a SyntaxNode, kinds: &[&str], used: Use<'_>) -> Option<Variable<'a>> {
    node.children.iter().filter(|c| kinds.contains(&c.kind.as_str())).find_map(|c| holder_of(c, used)).map(typed)
}

fn caught<'a>(block: &'a SyntaxNode, used: Use<'_>) -> Option<Variable<'a>> {
    child(block, "simpleIdentifier").filter(|n| text(n) == used.name)?;
    Some(child(block, "userType").map_or(Variable::Unread, Variable::Typed))
}

fn sets(setter: &SyntaxNode, used: Use<'_>) -> bool {
    setter.children.iter().any(|part| match part.kind.as_str() {
        "simpleIdentifier" => text(part) == used.name,
        "parameter" => holder_of(part, used).is_some(),
        _ => false,
    })
}

/// Whether the subject of a `when` declares the name, as `when (val x = next())`.
fn subject_declares(when: &SyntaxNode, used: Use<'_>) -> bool {
    when.children.iter().filter(|c| c.kind == "expression").any(|subject| {
        visits(subject, &|kind| kind == "atomicExpression").iter().any(|visit| {
            has_token(visit.node, "val") && child(visit.node, "identifier").is_some_and(|n| text(n) == used.name)
        })
    })
}

/// The constructor parameter or property of a class that has the name. A supertype may declare a
/// name that the class does not.
fn in_class<'a>(file: &File<'a>, class: &'a SyntaxNode, used: Use<'_>, in_function: bool) -> Option<Variable<'a>> {
    if let Some(holder) = class_parameters(class).into_iter().find_map(|p| holder_of(p, used)) {
        // A plain constructor parameter is not seen inside the functions of the class.
        let seen = !in_function || has_token(holder, "val") || has_token(holder, "var");
        return Some(if seen { typed(holder) } else { Variable::Unread });
    }
    file.member_table(class)
        .properties(used.name)
        .iter()
        .find_map(|declaration| property(declaration, used))
        .or_else(|| (!supertypes(class).is_empty()).then_some(Variable::Unread))
}

/// What a property declaration of the name says.
fn property<'a>(declaration: &'a SyntaxNode, used: Use<'_>) -> Option<Variable<'a>> {
    if declaration.kind != "propertyDeclaration" || !matches!(extension_receiver(declaration), Extension::Not) {
        return None;
    }
    let holder = declaration
        .children
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "variableDeclaration" | "multiVariableDeclaration"))
        .find_map(|c| holder_of(c, used))?;
    if has_token(declaration, "by") || child(declaration, "getter").is_some() {
        return Some(Variable::Unread);
    }
    if child(holder, "type").is_some() {
        return Some(typed(holder));
    }
    let fixed = has_token(declaration, "val") && child(declaration, "variableDeclaration").is_some();
    let initializer = child(declaration, "expression").filter(|_| fixed);
    Some(initializer.map_or(Variable::Unread, Variable::SetFrom))
}
