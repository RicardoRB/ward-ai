//! A local collection that is only ever modified in place and never read: every use of the
//! variable is a statement that calls a mutating method on it.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const COLLECTIONS: [&str; 15] = [
    "List",
    "ArrayList",
    "LinkedList",
    "Set",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "Map",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "Collection",
    "Deque",
    "ArrayDeque",
    "Queue",
];
const MUTATORS: [&str; 13] = [
    "add",
    "addAll",
    "put",
    "putAll",
    "remove",
    "removeAll",
    "clear",
    "sort",
    "removeIf",
    "push",
    "offer",
    "addFirst",
    "addLast",
];
const DECLARATOR_ID: &str = "variableDeclaratorId";
const EXPRESSION: &str = "expression";

/// The finder of the unused-collection-modified check, reported at the declaration.
pub fn unused_collection_modified() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for method in visits(root, &|kind| kind == "methodDeclaration") {
            for local in visits(method.node, &|kind| kind == "localVariableDeclaration") {
                let name = declared_name(local.node);
                if !name.is_empty()
                    && builds_collection(&text(local.node))
                    && only_mutated(method.node, &name)
                {
                    hits.push(Hit::at(local.node.span));
                }
            }
        }
        hits
    })
}

fn declared_name(local: &SyntaxNode) -> String {
    let ids = visits(local, &|kind| kind == DECLARATOR_ID);
    if ids.len() == 1 {
        text(ids[0].node)
    } else {
        String::new()
    }
}

/// `[final][java.util.]Type[<...>]name=new...` over the joined text of the declaration.
fn builds_collection(declaration: &str) -> bool {
    let rest = declaration.strip_prefix("final").unwrap_or(declaration);
    let rest = rest.strip_prefix("java.util.").unwrap_or(rest);
    COLLECTIONS
        .iter()
        .filter_map(|collection| rest.strip_prefix(collection))
        .any(named_new)
}

fn named_new(rest: &str) -> bool {
    let plain = assigns_new(rest);
    plain
        || (rest.starts_with('<')
            && rest
            .match_indices('>')
            .any(|(at, _)| assigns_new(&rest[at + 1..])))
}

fn assigns_new(rest: &str) -> bool {
    let word = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .count();
    word > 0 && rest[word..].starts_with("=new")
}

fn only_mutated(method: &SyntaxNode, name: &str) -> bool {
    let mut mutations = 0;
    for usage in visits(method, &|kind| kind == "identifier") {
        let declaration = usage.parent().is_some_and(|p| p.kind == DECLARATOR_ID);
        if text(usage.node) != name || declaration {
            continue;
        }
        if !is_mutation_statement(&usage, name) {
            return false;
        }
        mutations += 1;
    }
    mutations > 0
}

fn is_mutation_statement(usage: &Visit<'_>, name: &str) -> bool {
    let up = &usage.ancestors;
    let expressions: Vec<&SyntaxNode> = up
        .iter()
        .copied()
        .filter(|node| node.kind == EXPRESSION)
        .collect();
    let Some(invocation) = expressions
        .len()
        .checked_sub(2)
        .map(|index| expressions[index])
    else {
        return false;
    };
    let at = up.iter().position(|node| std::ptr::eq(*node, invocation));
    mutates(&text(invocation), name)
        && at.is_some_and(|at| at > 0 && expression_statement(up[at - 1]))
}

fn mutates(written: &str, name: &str) -> bool {
    written
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|rest| {
            MUTATORS.iter().any(|mutator| {
                rest.strip_prefix(mutator)
                    .is_some_and(|after| after.starts_with('('))
            })
        })
}

/// An expression statement is the expression and a semicolon; `if (x)` also has one.
fn expression_statement(statement: &SyntaxNode) -> bool {
    statement.kind == "statement"
        && statement.children.len() == 2
        && statement.children[1].kind == "';'"
}
