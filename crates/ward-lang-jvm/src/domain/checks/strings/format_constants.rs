//! The final fields of a Java file that hold a string literal, or a concatenation of literals, read
//! as the format of a formatting call. A name that the file declares more than once, as a field, a
//! parameter or a local variable, is not read, because the call may mean another declaration.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{kid, modifiers};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const BODY: &str = "\"((?:[^\"\\\\]|\\\\.)*+)\"";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// Maps the name of each readable constant of the file to the source text of its value.
pub fn of(root: &SyntaxNode) -> BTreeMap<String, String> {
    let mut declared: BTreeMap<String, usize> = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "variableDeclaratorId") {
        *declared.entry(text(visit.node)).or_default() += 1;
    }
    let mut constants = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "fieldDeclaration") {
        if !modifiers(&visit).iter().any(|word| word == "final") {
            continue;
        }
        for declarator in all_descendants(visit.node)
            .into_iter()
            .filter(|node| node.kind == "variableDeclarator")
        {
            read(declarator, &declared, &mut constants);
        }
    }
    constants
}

fn read(
    declarator: &SyntaxNode,
    declared: &BTreeMap<String, usize>,
    constants: &mut BTreeMap<String, String>,
) {
    let name = kid(declarator, "variableDeclaratorId")
        .map(text)
        .filter(|name| declared.get(name) == Some(&1));
    let value = kid(declarator, "variableInitializer").and_then(|init| value(&text(init)));
    if let (Some(name), Some(value)) = (name, value) {
        constants.insert(name, value);
    }
}

static LITERAL: LazyLock<Builtin> = LazyLock::new(|| pattern(BODY));
static CONCATENATION: LazyLock<Builtin> =
    LazyLock::new(|| pattern(&format!("^{BODY}(?:\\s*+\\+\\s*+{BODY})*+$")));

/// The source text of a literal or of concatenated literals, without the quotes.
pub fn value(expression: &str) -> Option<String> {
    if !CONCATENATION.is_whole_match(expression) {
        return None;
    }
    let literals = LITERAL.captures_all(expression);
    Some(literals.iter().map(|found| found.text(1)).collect())
}
