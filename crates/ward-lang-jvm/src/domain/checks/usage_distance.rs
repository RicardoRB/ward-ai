//! A local variable whose first use comes more than the allowed number of statements after its
//! declaration in the same block. Final variables are skipped on request, and a first use that
//! is only inside a nested block is not reported. A variable that starts a time measurement is
//! skipped.
//!
//! shortcut: a use is any name leaf with the variable's text, so a member access of the same
//! name counts as a use too.
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const NOT_ENTERED: [&str; 2] = ["block", "classBody"];
const NESTED: [&str; 3] = ["block", "classBody", "lambdaExpression"];
/// Readings of a clock: declared where the measured time starts, so they cannot move.
const CLOCK_READINGS: [&str; 5] = [
    "System.currentTimeMillis()",
    "System.nanoTime()",
    "Instant.now()",
    "java.time.Instant.now()",
    "Stopwatch.createStarted()",
];

/// The finder of the `variable-declaration-usage-distance` check; `{value}` is the name and
/// `{max}` the allowed distance.
pub fn variable_declaration_usage_distance(allowed: usize, ignore_finals: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for block in visits(root, &|kind| kind == "block") {
            let statements: Vec<&SyntaxNode> = block
                .node
                .children
                .iter()
                .filter(|c| c.kind == "blockStatement")
                .collect();
            for (index, statement) in statements.iter().enumerate() {
                for declaration in locals(statement) {
                    if ignore_finals && is_final(declaration) {
                        continue;
                    }
                    hits.extend(too_far(declaration, &statements, index, allowed));
                }
            }
        }
        hits
    })
}

fn too_far(
    declaration: &SyntaxNode,
    statements: &[&SyntaxNode],
    index: usize,
    allowed: usize,
) -> Vec<Hit> {
    declarators(declaration)
        .into_iter()
        .filter(|declarator| !reads_clock(declarator))
        .filter_map(|declarator| {
            let name = *leaves(declarator).first()?;
            let written = leaf_text(name);
            (distance_to_use(statements, index, written) > allowed)
                .then(|| Hit::with_limit(name.span, written, allowed.to_string()))
        })
        .collect()
}

fn reads_clock(declarator: &SyntaxNode) -> bool {
    declarator
        .children
        .iter()
        .any(|part| part.kind == "variableInitializer" && CLOCK_READINGS.contains(&text(part).as_str()))
}

fn distance_to_use(statements: &[&SyntaxNode], declared: usize, name: &str) -> usize {
    for (index, statement) in statements.iter().enumerate().skip(declared + 1) {
        if uses_outside_nested(statement, name) {
            return index - declared - 1;
        }
        if leaves(statement).iter().any(|leaf| leaf_text(leaf) == name) {
            return 0;
        }
    }
    0
}

fn uses_outside_nested(node: &SyntaxNode, name: &str) -> bool {
    if NESTED.contains(&node.kind.as_str()) {
        return false;
    }
    if node.children.is_empty() {
        return leaf_text(node) == name;
    }
    node.children.iter().any(|child| uses_outside_nested(child, name))
}

fn locals(statement: &SyntaxNode) -> Vec<&SyntaxNode> {
    statement
        .children
        .iter()
        .filter(|c| c.kind == "localVariableDeclaration")
        .collect()
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "variableDeclarator" {
            found.push(child);
        } else if !NOT_ENTERED.contains(&child.kind.as_str()) {
            found.extend(declarators(child));
        }
    }
    found
}

fn is_final(declaration: &SyntaxNode) -> bool {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == "variableModifier")
        .any(|modifier| leaves(modifier).iter().any(|leaf| leaf_text(leaf) == "final"))
}
