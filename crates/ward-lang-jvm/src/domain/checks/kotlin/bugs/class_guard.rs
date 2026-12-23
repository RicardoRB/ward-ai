//! The guard of an `equals` by class, `if (javaClass != other?.javaClass) return false`: a value
//! whose class is that of `this` is not null.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const NEWLINE: &str = "NL";
const FUNCTION: &str = "functionDeclaration";
const STATEMENTS: &str = "statements";
const CONJUNCTION: &str = "conjunction";
const DISJUNCTION: &str = "disjunction";
const IF: &str = "ifExpression";
const BODY: &str = "controlStructureBody";
const OWN_CLASS: [&[&str]; 3] = [
    &["javaClass"],
    &["this", ".", "javaClass"],
    &["this", "::", "class"],
];
const CLASS_OF_NAME: [&[&str]; 3] = [
    &["?", ".", "javaClass"],
    &[".", "javaClass"],
    &["::", "class"],
];
const LEAVES: [&str; 4] = ["return", "throw", "continue", "break"];

/// Whether the code reaches `node`, below `ancestors`, only after it found the class of `name` to
/// be the class of `this`, in the function that holds it and never writes `name`.
pub(super) fn has_own_class(ancestors: &[&SyntaxNode], node: &SyntaxNode, name: &str) -> bool {
    let Some(start) = ancestors.iter().rposition(|outer| outer.kind == FUNCTION) else {
        return false;
    };
    let path = &ancestors[start..];
    let children = path.iter().skip(1).copied().chain([node]);
    !written(path[0], name)
        && path
            .iter()
            .zip(children)
            .any(|(parent, child)| guarded(parent, child, name))
}

/// The children of a node, without line breaks.
fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| c.kind != NEWLINE).collect()
}

/// The node below the wrappers that hold nothing but it.
fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    match parts(node).as_slice() {
        [only] => unwrapped(only),
        _ => node,
    }
}

fn tokens<'a>(node: &'a SyntaxNode, found: &mut Vec<String>) -> &'a SyntaxNode {
    if node.children.is_empty() {
        found.push(text(node));
    }
    for child in parts(node) {
        tokens(child, found);
    }
    node
}

fn spelled(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    tokens(node, &mut found);
    found
}

fn written(node: &SyntaxNode, name: &str) -> bool {
    let children = parts(node);
    let assigns = children.iter().any(|c| c.kind == "assignmentOperator")
        && children
            .first()
            .is_some_and(|target| spelled(target) == [name]);
    assigns || children.into_iter().any(|child| written(child, name))
}

/// Whether `parent` reaches `child` only when the class of `name` is that of `this`.
fn guarded(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    let is = |node: &SyntaxNode| node.span == child.span && node.kind == child.kind;
    let children = parts(parent);
    let mut before = children.iter().take_while(|node| !is(node));
    match parent.kind.as_str() {
        STATEMENTS => before.any(|statement| {
            early_exit(statement).is_some_and(|condition| implies(condition, false, name))
        }),
        CONJUNCTION => before.any(|operand| implies(operand, true, name)),
        IF => branch_guarded(&children, child, name),
        _ => false,
    }
}

fn branch_guarded(children: &[&SyntaxNode], child: &SyntaxNode, name: &str) -> bool {
    let Some(condition) = children.get(2) else {
        return false;
    };
    let branch = children
        .iter()
        .filter(|c| c.kind == BODY)
        .position(|body| body.span == child.span);
    branch.is_some_and(|index| implies(condition, index == 0, name))
}

/// The condition of an `if` statement whose first branch always leaves.
fn early_exit(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let found = unwrapped(statement);
    if found.kind != IF {
        return None;
    }
    let children = parts(found);
    let body = children.iter().find(|c| c.kind == BODY)?;
    leaves(body).then(|| children.get(2).copied()).flatten()
}

fn leaves(node: &SyntaxNode) -> bool {
    let children = parts(node);
    match children.as_slice() {
        [only] => leaves(only),
        [first, ..] if node.kind == "jumpExpression" => LEAVES.contains(&text(first).as_str()),
        [_, statements, _] if node.kind == "block" => parts(statements)
            .into_iter()
            .rfind(|c| c.kind == "statement")
            .is_some_and(leaves),
        _ => false,
    }
}

/// Whether `condition` having the value `truth` means that the class of `name` is that of `this`.
fn implies(condition: &SyntaxNode, truth: bool, name: &str) -> bool {
    let found = unwrapped(condition);
    let children = parts(found);
    let any = |value: bool| children.iter().any(|operand| implies(operand, value, name));
    match (found.kind.as_str(), children.as_slice()) {
        ("parenthesizedExpression", [_, inner, _]) => implies(inner, truth, name),
        (CONJUNCTION, _) => truth && any(true),
        (DISJUNCTION, _) => !truth && any(false),
        (_, [left, operator, right]) => {
            let equal = match text(unwrapped(operator)).as_str() {
                "==" => truth,
                "!=" => !truth,
                _ => false,
            };
            equal && (compares_classes(left, right, name) || compares_classes(right, left, name))
        }
        _ => false,
    }
}

fn compares_classes(own: &SyntaxNode, other: &SyntaxNode, name: &str) -> bool {
    let own = spelled(own);
    let other = spelled(other);
    let of_name = other.split_first().is_some_and(|(first, rest)| {
        first == name && CLASS_OF_NAME.iter().any(|form| rest == *form)
    });
    of_name && OWN_CLASS.iter().any(|form| own == *form)
}
