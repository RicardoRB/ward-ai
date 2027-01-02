//! A method that fills an object only once: a boolean field, set by the method and never cleared,
//! stops every later call before it writes.
use crate::domain::checks::jnodes::{members_of, name};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// Where the branch stands among the children of an `if` without `else`, and how many there are.
const THEN: usize = 4;
const IF_WITHOUT_ELSE: usize = 5;

/// Whether the `readExternal` at `visit` is guarded by such a flag.
#[must_use]
pub fn filled_once(visit: &Visit<'_>) -> bool {
    let Some(class) = visit.ancestors.iter().rev().find(|a| a.kind == "classDeclaration") else {
        return false;
    };
    let Some(body) = body_of(class, visit.node) else {
        return false;
    };
    flags(class).iter().any(|flag| guards(body, flag) && never_cleared(class, flag) && constructors_fill(class, flag))
}

/// The statements that run: the method's own, or those of the `synchronized` block that is all of
/// it, or those of the private method that is all of it.
fn body_of<'a>(class: &'a SyntaxNode, method: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
    let block = method.child("methodBody").and_then(|body| body.child("block"))?;
    let [only] = statements(block)[..] else {
        return Some(block);
    };
    let statement = only.child("statement");
    if let Some(inner) = statement
        .filter(|s| s.children.first().is_some_and(|c| c.kind == "'synchronized'"))
        .and_then(|s| s.child("block"))
    {
        return Some(inner);
    }
    let delegate = statement
        .and_then(|s| s.child("expression"))
        .filter(|e| matches!(e.children.as_slice(), [call] if call.kind == "methodCall"))
        .and_then(|e| e.children.first())
        .and_then(|call| call.child("identifier"))
        .map(text);
    let Some(called) = delegate else {
        return Some(block);
    };
    // With overloads the name does not say which one runs.
    let named: Vec<_> = members_of(class)
        .into_iter()
        .filter(|member| member.node.kind == "methodDeclaration" && name(member.node) == called)
        .collect();
    let [member] = &named[..] else {
        return Some(block);
    };
    if !crate::domain::checks::jnodes::holder_modifiers(member.holder).iter().any(|w| w == "private") {
        return Some(block);
    }
    member.node.child("methodBody").and_then(|body| body.child("block"))
}

fn statements(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    block.children.iter().filter(|c| c.kind == "blockStatement").collect()
}

fn flags(class: &SyntaxNode) -> Vec<String> {
    members_of(class)
        .iter()
        .filter(|member| member.node.kind == "fieldDeclaration")
        .filter(|member| member.node.child("typeType").is_some_and(|ty| text(ty) == "boolean"))
        .flat_map(|member| crate::domain::checks::jnodes::field_names(member.node))
        .collect()
}

/// `if (flag) throw ...;` before every write and `flag = true;` after it, or one
/// `if (!flag) { ...; flag = true; }` that is the whole body.
fn guards(body: &SyntaxNode, flag: &str) -> bool {
    let all = statements(body);
    let Some(first) = all.first().and_then(|s| s.child("statement")) else {
        return false;
    };
    let parts = &first.children;
    if parts.first().is_none_or(|k| k.kind != "'if'") || parts.len() != IF_WITHOUT_ELSE {
        return false;
    }
    let condition = text(&parts[2]);
    let (reads, negated) = (condition.trim_start_matches('!'), condition.starts_with('!'));
    if reads != flag && reads != format!("this.{flag}") {
        return false;
    }
    if negated {
        return all.len() == 1 && parts[THEN].child("block").is_some_and(|block| reaches_set(&statements(block), flag));
    }
    leaves(&parts[THEN]) && reaches_set(&all[1..], flag)
}

/// Whether one of the statements sets the flag and none before it returns: a path that returns in
/// between leaves the flag clear, so a later call writes again.
fn reaches_set(statements: &[&SyntaxNode], flag: &str) -> bool {
    let set = statements.iter().position(|statement| statement.child("statement").is_some_and(|s| is_set(s, flag)));
    set.is_some_and(|at| !statements[..at].iter().any(|statement| returns(statement)))
}

/// Whether the node returns from the method; a lambda or a class body in it returns from its own.
fn returns(node: &SyntaxNode) -> bool {
    !matches!(node.kind.as_str(), "lambdaExpression" | "classBody")
        && (node.kind == "'return'" || node.children.iter().any(returns))
}

fn is_set(statement: &SyntaxNode, flag: &str) -> bool {
    let written = text(statement);
    written == format!("{flag}=true;") || written == format!("this.{flag}=true;")
}

fn leaves(statement: &SyntaxNode) -> bool {
    match statement.children.first() {
        Some(first) if first.kind == "block" => match statements(first).as_slice() {
            [only] => only.child("statement").is_some_and(leaves),
            _ => false,
        },
        Some(first) => matches!(first.kind.as_str(), "'return'" | "'throw'"),
        None => false,
    }
}

/// No assignment gives the flag anything but `true`.
fn never_cleared(class: &SyntaxNode, flag: &str) -> bool {
    all_descendants(class).into_iter().filter(|n| n.kind == "expression").all(|node| match node.children.as_slice() {
        [left, op, right] if op.kind == "'='" || op.kind.ends_with("='") && !matches!(op.kind.as_str(), "'=='" | "'!='" | "'<='" | "'>='") => {
            let target = text(left);
            (target != flag && target != format!("this.{flag}")) || (op.kind == "'='" && text(right) == "true")
        }
        _ => true,
    })
}

/// A constructor that takes values fills the object, so it has to set the flag as well.
fn constructors_fill(class: &SyntaxNode, flag: &str) -> bool {
    members_of(class)
        .iter()
        .filter(|member| member.node.kind == "constructorDeclaration")
        .filter(|member| member.node.child("formalParameters").is_some_and(|list| list.children.len() > 2))
        .all(|member| {
            all_descendants(member.node)
                .into_iter()
                .any(|n| n.kind == "statement" && (is_set(n, flag) || text(n).starts_with("this(")))
        })
}
