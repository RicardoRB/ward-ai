//! A local builder created with the default capacity whose literal appends, later in the same
//! block, add up to more than that capacity.
//!
//! shortcut: only appends of a string literal to the variable count, by the literal's written
//! length; other appends count as nothing and nested blocks are not searched.
use super::support::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The capacity of a builder created with no argument.
const DEFAULT_CAPACITY: usize = 16;
const LITERAL_APPEND: &str = "\\.append\\(\"((?:[^\"\\\\]|\\\\.)*+)\"\\);$";

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// The finder of the `insufficient-string-buffer-declaration` check.
pub fn insufficient_string_buffer() -> FindBoxed {
    let declaration = pattern(
        "^(?:java\\.lang\\.)?(StringBuilder|StringBuffer)(\\w+)=new(?:java\\.lang\\.)?\\1\\(\\);$",
    );
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for block in visits(root, &|kind| kind == "block") {
            let statements: Vec<_> = block
                .node
                .children
                .iter()
                .filter(|node| !node.kind.starts_with('\''))
                .collect();
            for (index, statement) in statements.iter().enumerate() {
                let Some(found) = declaration.whole_captures(&text(statement)) else {
                    continue;
                };
                let later = &statements[index + 1..];
                if appended_length(later, found.text(2)) > DEFAULT_CAPACITY {
                    hits.push(Hit::at(statement.span));
                }
            }
        }
        hits
    })
}

fn appended_length(statements: &[&ward_analysis_api::domain::ir::SyntaxNode], name: &str) -> usize {
    let append = pattern(&format!("^{}{LITERAL_APPEND}", regex_quote(name)));
    statements
        .iter()
        .filter_map(|statement| {
            append
                .captures(&text(statement))
                .map(|found| found.text(1).chars().count())
        })
        .sum()
}

/// A variable name is word characters only, so it needs no escaping beyond `$`.
fn regex_quote(name: &str) -> String {
    name.replace('$', "\\$")
}
