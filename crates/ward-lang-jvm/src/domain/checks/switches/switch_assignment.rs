//! Whether the compiler needs the `default` of a switch statement for definite assignment.
//!
//! An old-style enum switch statement need not be exhaustive (JLS 14.11.2), so without `default` it
//! can be left with no label matched. A variable that only the switch gives its first value is then
//! not definitely assigned: a local that is read after the switch, or a blank `final` field that a
//! constructor or initializer must assign.
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kids};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const BLOCK_STATEMENT: &str = "blockStatement";
const BLOCK: &str = "block";
const CLASS_BODY: &str = "classBody";
const DEFERRED: [&str; 2] = ["lambdaExpression", CLASS_BODY];

/// Whether removing `default` leaves a variable without a value. `chain` runs from the root to the
/// switch statement.
pub fn needed(chain: &[&SyntaxNode]) -> bool {
    let Some(switch) = chain.last() else {
        return false;
    };
    assigned_names(switch).iter().any(|name| match local(chain, name) {
        Some(local) => local.blank && !local.assigned_before(chain, name) && read_after(chain[local.level], switch, name),
        None => !is_parameter(chain, name) && blank_final_field(chain, name),
    })
}

/// The descendants of `node` that run where it runs: lambda and class bodies are left out.
fn immediate(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = vec![node];
    for child in node.children.iter().filter(|c| !DEFERRED.contains(&c.kind.as_str())) {
        found.extend(immediate(child));
    }
    found
}

/// The name an expression names as `x` or `this.x`.
fn variable(expression: &SyntaxNode) -> Option<(String, bool)> {
    match expression.children.as_slice() {
        [primary] => primary.child("identifier").map(|id| (text(id), false)),
        [this, dot, member] if dot.kind == "'.'" && member.kind == "identifier" && text(this) == "this" => {
            Some((text(member), true))
        }
        _ => None,
    }
}

/// The target of a plain assignment `target = value`.
fn assignment_target(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match expression.children.as_slice() {
        [target, op, _] if op.kind == "'='" => Some(target),
        _ => None,
    }
}

/// The name the statement `name = value;` assigns.
fn assigned_by(block_statement: &SyntaxNode) -> Option<String> {
    let expression = block_statement.child("statement")?.child("expression")?;
    variable(assignment_target(expression)?).map(|(name, _)| name)
}

/// The names assigned in the switch that are not declared in it.
fn assigned_names(switch: &SyntaxNode) -> BTreeSet<String> {
    let nodes = immediate(switch);
    let declared: BTreeSet<String> = nodes.iter().filter(|n| n.kind == "variableDeclaratorId").flat_map(|n| kids(n, "identifier")).map(text).collect();
    nodes
        .into_iter()
        .filter_map(assignment_target)
        .filter_map(variable)
        .filter(|(name, through_this)| *through_this || !declared.contains(name))
        .map(|(name, _)| name)
        .collect()
}

struct Local {
    /// The position in the chain of the block that declares the variable.
    level: usize,
    /// Whether it is declared without a value.
    blank: bool,
}

impl Local {
    /// Whether a statement that always runs before the switch gives the variable a value.
    fn assigned_before(&self, chain: &[&SyntaxNode], name: &str) -> bool {
        (self.level..chain.len() - 1).any(|level| {
            chain[level]
                .children
                .iter()
                .take_while(|child| !std::ptr::eq(*child, chain[level + 1]))
                .any(|child| assigned_by(child).as_deref() == Some(name))
        })
    }
}

/// The local `name` in scope at the switch: the nearest declaration before it.
fn local(chain: &[&SyntaxNode], name: &str) -> Option<Local> {
    (0..chain.len() - 1).rev().find_map(|level| {
        chain[level]
            .children
            .iter()
            .take_while(|child| !std::ptr::eq(*child, chain[level + 1]))
            .filter(|child| child.kind == BLOCK_STATEMENT)
            .filter_map(|child| child.child("localVariableDeclaration"))
            .flat_map(all_descendants)
            .find(|d| d.kind == "variableDeclarator" && field_names(d).iter().any(|n| n == name))
            .map(|d| Local { level, blank: d.child("'='").is_none() })
    })
}

/// Whether `name` is read after the switch where no later statement has given it a value first.
fn read_after(scope: &SyntaxNode, switch: &SyntaxNode, name: &str) -> bool {
    reads(scope, switch.span.end_offset(), name)
}

fn reads(node: &SyntaxNode, after: usize, name: &str) -> bool {
    if node.span.end_offset() <= after {
        return false;
    }
    if node.kind == "primary" {
        return node.span.start_offset() >= after && node.child("identifier").is_some_and(|id| text(id) == name);
    }
    // the target of an assignment is written, not read
    let skipped = assignment_target(node).filter(|t| variable(t).is_some_and(|(written, _)| written == name));
    let mut rewritten = false;
    node.children.iter().any(|child| {
        if rewritten || skipped.is_some_and(|t| std::ptr::eq(t, child)) {
            return false;
        }
        let found = reads(child, after, name);
        rewritten = child.kind == BLOCK_STATEMENT && child.span.start_offset() >= after && assigned_by(child).as_deref() == Some(name);
        found
    })
}

fn is_parameter(chain: &[&SyntaxNode], name: &str) -> bool {
    chain
        .iter()
        .flat_map(|node| node.children.iter().filter(|c| c.kind == "formalParameters" || c.kind == "lambdaParameters"))
        .flat_map(field_names)
        .any(|parameter| parameter == name)
}

/// Whether the switch is in a constructor or initializer of a class that declares `name` as a
/// `final` field without a value.
fn blank_final_field(chain: &[&SyntaxNode], name: &str) -> bool {
    let Some(at) = chain.iter().rposition(|node| node.kind == CLASS_BODY) else {
        return false;
    };
    let member = &chain[at + 1..];
    let initializes = member.iter().any(|n| n.kind == "constructorDeclaration")
        || member.first().is_some_and(|holder| holder.child(BLOCK).is_some());
    let assigned = member.windows(2).any(|pair| {
        pair[0].kind == BLOCK
            && pair[0]
                .children
                .iter()
                .take_while(|child| !std::ptr::eq(*child, pair[1]))
                .any(|child| assigned_by(child).as_deref() == Some(name))
    });
    initializes && !assigned && declares_blank_final(chain[at], name)
}

fn declares_blank_final(body: &SyntaxNode, name: &str) -> bool {
    kids(body, "classBodyDeclaration").into_iter().any(|holder| {
        let field = holder.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration"));
        holder_modifiers(holder).iter().any(|m| m == "final")
            && field.is_some_and(|field| {
                all_descendants(field)
                    .into_iter()
                    .filter(|n| n.kind == "variableDeclarator")
                    .any(|d| d.child("'='").is_none() && field_names(d).iter().any(|n| n == name))
            })
    })
}
