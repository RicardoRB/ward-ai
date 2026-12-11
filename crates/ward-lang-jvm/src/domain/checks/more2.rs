//! Java checks on `equals`/`hashCode` pairs, null returns of collections and early declarations.
use super::jnodes::{is_object, kid, kids, name, parameter_types, simple_name};
use super::members;
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).expect("a valid built-in pattern")
}

const CONTAINERS: [&str; 4] = [
    "classBody",
    "classBodyDeclaration",
    "memberDeclaration",
    "enumBodyDeclarations",
];

/// The methods of a type with the member declaration that holds each.
fn type_methods<'a>(
    node: &'a SyntaxNode,
    scope: Option<&'a SyntaxNode>,
    out: &mut Vec<(Option<&'a SyntaxNode>, &'a SyntaxNode)>,
) {
    let here = if node.kind == "classBodyDeclaration" {
        Some(node)
    } else {
        scope
    };
    for child in &node.children {
        if child.kind == members::METHOD {
            out.push((here, child));
        } else if CONTAINERS.contains(&child.kind.as_str()) {
            type_methods(child, here, out);
        }
    }
}

fn find_method<'a>(
    all: &[(Option<&'a SyntaxNode>, &'a SyntaxNode)],
    wanted: &str,
    with_object: bool,
) -> Option<(Option<&'a SyntaxNode>, &'a SyntaxNode)> {
    all.iter().copied().find(|(_, method)| {
        let types = parameter_types(method);
        name(method) == wanted
            && if with_object {
                types.len() == 1 && is_object(&types[0])
            } else {
                types.is_empty()
            }
    })
}

/// A type that declares `equals(Object)` without `hashCode()` or the other way round.
pub fn equals_hash_code(kinds: BTreeSet<String>, at_type: bool) -> FindBoxed {
    let kinds: BTreeSet<String> = if kinds.is_empty() {
        ["classDeclaration", "enumDeclaration", "recordDeclaration"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    } else {
        kinds
    };
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| kinds.contains(k)) {
            let mut all = Vec::new();
            type_methods(visit.node, None, &mut all);
            let equals = find_method(&all, "equals", true);
            let hash_code = find_method(&all, "hashCode", false);
            if equals.is_some() == hash_code.is_some() {
                continue;
            }
            if at_type {
                found.push(Hit::at(visit.node.span));
            } else if let Some((scope, method)) = equals.or(hash_code) {
                found.push(Hit::at(scope.unwrap_or(method).span));
            }
        }
        found
    })
}

const COLLECTIONS: [&str; 20] = [
    "Collection",
    "List",
    "Set",
    "Map",
    "SortedSet",
    "SortedMap",
    "NavigableSet",
    "NavigableMap",
    "Queue",
    "Deque",
    "ArrayList",
    "LinkedList",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "Vector",
    "ArrayDeque",
];

fn returns_collection(method: &SyntaxNode) -> bool {
    let written = method
        .children
        .iter()
        .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
        .map(text)
        .unwrap_or_default();
    let head = written.split('<').next().unwrap_or(&written);
    written.ends_with(']') || COLLECTIONS.contains(&simple_name(head))
}

fn null_returns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "lambdaExpression" | "classBody") {
        return;
    }
    if node.kind == "statement" && text(node) == "returnnull;" {
        found.push(node);
        return;
    }
    for child in &node.children {
        null_returns(child, found);
    }
}

/// A method returning a collection or an array that returns `null`.
pub fn return_empty_collection() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|m| returns_collection(m))
            .flat_map(|m| {
                let mut found = Vec::new();
                for child in &m.children {
                    null_returns(child, &mut found);
                }
                found
            })
            .map(|s| Hit::at(s.span))
            .collect()
    })
}

fn is_impure(node: &SyntaxNode) -> bool {
    all_descendants(node)
        .iter()
        .any(|n| n.kind == "arguments" || n.kind == "'new'")
}

fn leaf_tokens(statement: &SyntaxNode) -> String {
    leaves(statement)
        .into_iter()
        .map(leaf_text)
        .filter(|t| !t.starts_with('"'))
        .fold(String::new(), |mut out, t| {
            out.push(' ');
            out.push_str(t);
            out
        })
}

/// The tokens of a statement that run when it runs: a lambda body only runs when something calls it.
fn executed_tokens(statement: &SyntaxNode) -> String {
    fn collect(node: &SyntaxNode, out: &mut String) {
        if node.kind == "lambdaExpression" {
            return;
        }
        if node.children.is_empty() {
            if !leaf_text(node).starts_with('"') {
                out.push(' ');
                out.push_str(leaf_text(node));
            }
            return;
        }
        node.children.iter().for_each(|child| collect(child, out));
    }
    let mut out = String::new();
    collect(statement, &mut out);
    out
}

fn exit_before_use(
    following: &[&SyntaxNode],
    name: &str,
    exit: &JavaRegex,
    throw: &JavaRegex,
) -> bool {
    let quoted: String = name
        .chars()
        .flat_map(|c| {
            if c.is_alphanumeric() || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect();
    let used = pattern(&format!("(?<![\\w$.]){quoted}(?![\\w$])"));
    let mut exited = false;
    for statement in following {
        let written = leaf_tokens(statement);
        if used.is_match(&written) {
            return exited;
        }
        if is_impure(statement) && !throw.is_match(&written) {
            return false;
        }
        exited = exited || exit.is_match(&executed_tokens(statement));
    }
    false
}

/// A local declared before an early return or throw that does not use it.
pub fn premature_declaration() -> FindBoxed {
    let exit = pattern("(?:^|[^\\w$])(?:return|throw)(?![\\w$])");
    let throw = pattern("(?:^|[^\\w$])throw(?![\\w$])");
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            for (index, statement) in statements.iter().enumerate() {
                let Some(declaration) = kid(statement, "localVariableDeclaration") else {
                    continue;
                };
                let inside = all_descendants(declaration);
                let declarators: Vec<&&SyntaxNode> = inside
                    .iter()
                    .filter(|n| n.kind == "variableDeclarator")
                    .collect();
                let [declarator] = declarators.as_slice() else {
                    continue;
                };
                if is_impure(declarator) {
                    continue;
                }
                let variable = all_descendants(declarator)
                    .first()
                    .map(|n| name(n))
                    .unwrap_or_default();
                if exit_before_use(&statements[index + 1..], &variable, &exit, &throw) {
                    found.push(Hit::with(declaration.span, variable));
                }
            }
        }
        found
    })
}
