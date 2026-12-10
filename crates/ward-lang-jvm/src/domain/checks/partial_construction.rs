//! Double-checked locking on a volatile field that publishes a partly built object: inside the
//! inner null test, the field is assigned and then used again, by a field store or an array
//! store through it, before the lock is released. Primitive and `String` fields are skipped.
use super::jnodes::{field_names, members_of};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const NOT_REFERENCES: [&str; 9] = [
    "int", "long", "short", "byte", "char", "boolean", "float", "double", "String",
];
const CONDITION_AT: usize = 2;
const THEN_AT: usize = 4;

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// The finder of the `partial-construction` check; `{value}` is the field name.
pub fn partial_construction() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|kind| kind == "classDeclaration") {
            for field in volatile_references(class.node) {
                in_class(class.node, &field, &mut hits);
            }
        }
        hits
    })
}

fn volatile_references(class: &SyntaxNode) -> Vec<String> {
    members_of(class)
        .into_iter()
        .filter(|member| member.node.kind == "fieldDeclaration")
        .filter(|member| {
            let reference = member
                .node
                .children
                .iter()
                .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
                .map(text)
                .is_some_and(|ty| !NOT_REFERENCES.contains(&ty.as_str()));
            reference && is_volatile(member.holder)
        })
        .flat_map(|member| field_names(member.node))
        .collect()
}

fn is_volatile(holder: &SyntaxNode) -> bool {
    holder
        .children
        .iter()
        .filter(|c| ["modifier", "classOrInterfaceModifier", "annotation"].contains(&c.kind.as_str()))
        .any(|modifier| text(modifier) == "volatile")
}

fn in_class(class: &SyntaxNode, field: &str, hits: &mut Vec<Hit>) {
    let quoted = field.replace('$', "\\$");
    let test = pattern(&format!("^(?:this\\.)?{quoted}==null$"));
    for outer in all_descendants(class) {
        if !tests_null(outer, &test) {
            continue;
        }
        for sync in all_descendants(outer)
            .into_iter()
            .filter(|n| n.kind == "statement" && is_synchronized(n))
        {
            for inner in all_descendants(sync)
                .into_iter()
                .filter(|n| tests_null(n, &test))
            {
                published(inner, field, hits);
            }
        }
    }
}

fn tests_null(node: &SyntaxNode, test: &JavaRegex) -> bool {
    let parts = &node.children;
    node.kind == "statement"
        && parts.len() > CONDITION_AT
        && parts[0].kind == "'if'"
        && test.is_whole_match(&text(&parts[CONDITION_AT]))
}

fn is_synchronized(statement: &SyntaxNode) -> bool {
    statement.children.iter().any(|part| part.kind == "'synchronized'")
}

fn published(inner: &SyntaxNode, field: &str, hits: &mut Vec<Hit>) {
    let Some(then) = inner.children.get(THEN_AT) else {
        return;
    };
    let statements: Vec<&SyntaxNode> = all_descendants(then)
        .into_iter()
        .find(|n| n.kind == "block")
        .map(|block| {
            block
                .children
                .iter()
                .filter(|c| c.kind == "blockStatement")
                .collect()
        })
        .unwrap_or_default();
    let quoted = field.replace('$', "\\$");
    let assign = pattern(&format!("^(?:this\\.)?{quoted}=[^=]"));
    let store = pattern(&format!("^(?:this\\.)?{quoted}(?:\\.\\w+|\\[.*\\])=[^=]"));
    let mut assigned = false;
    for statement in statements {
        let written = text(statement);
        if assigned && store.is_match(&written) {
            hits.push(Hit::with(statement.span, field));
        }
        assigned = assigned || assign.is_match(&written);
    }
}
