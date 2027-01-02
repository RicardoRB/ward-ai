//! A local variable whose first use comes more than the allowed number of statements after its
//! declaration in the same block. Final variables are skipped on request, and a first use that
//! is only inside a nested block is not reported. A variable that starts a time measurement is
//! skipped.
//!
//! shortcut: a use is any name leaf with the variable's text, so a member access of the same
//! name counts as a use too.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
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
/// The package of each simple name that starts a reading.
const CLOCK_TYPES: [(&str, &str); 2] = [("Instant", "java.time"), ("Stopwatch", "com.google.common.base")];

/// The readings that mean the library's clock in this file: a type of the same name that the file
/// declares or does not import from the library is the project's own.
fn clock_readings(root: &SyntaxNode) -> Vec<&'static str> {
    let imports: Vec<String> = root
        .children
        .iter()
        .filter(|c| c.kind == "importDeclaration")
        .map(text)
        .collect();
    let declared: Vec<String> = visits(root, &|kind| kind.ends_with("Declaration"))
        .into_iter()
        .filter(|v| matches!(v.node.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "recordDeclaration" | "enumDeclaration"))
        .flat_map(|v| v.node.children.iter().filter(|c| c.kind == "identifier").map(text))
        .collect();
    let library = |name: &str| {
        if declared.iter().any(|own| own == name) {
            return false;
        }
        CLOCK_TYPES.iter().find(|(ty, _)| *ty == name).is_none_or(|(ty, package)| {
            let named = format!("import{package}.{ty};");
            let all = format!("import{package}.*;");
            imports.iter().any(|import| *import == named || *import == all)
        })
    };
    CLOCK_READINGS
        .into_iter()
        .filter(|reading| library(reading.split('.').next().unwrap_or_default()))
        .collect()
}

/// The finder of the `variable-declaration-usage-distance` check; `{value}` is the name and
/// `{max}` the allowed distance.
pub fn variable_declaration_usage_distance(allowed: usize, ignore_finals: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        let clocks = clock_readings(root);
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
                    hits.extend(too_far(declaration, (&statements, index), allowed, &clocks));
                }
            }
        }
        hits
    })
}

fn too_far(
    declaration: &SyntaxNode,
    (statements, index): (&[&SyntaxNode], usize),
    allowed: usize,
    clocks: &[&str],
) -> Vec<Hit> {
    declarators(declaration)
        .into_iter()
        .filter(|declarator| !reads_clock(declarator, clocks))
        .filter_map(|declarator| {
            let name = *leaves(declarator).first()?;
            let written = leaf_text(name);
            (distance_to_use(statements, index, written) > allowed)
                .then(|| Hit::with_limit(name.span, written, allowed.to_string()))
        })
        .collect()
}

fn reads_clock(declarator: &SyntaxNode, clocks: &[&str]) -> bool {
    declarator
        .children
        .iter()
        .any(|part| part.kind == "variableInitializer" && clocks.contains(&text(part).as_str()))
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
