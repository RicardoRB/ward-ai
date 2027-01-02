//! Appends in a row to one builder.
use crate::domain::checks::declared_types::declared_type;
use crate::domain::checks::concurrency::field_scan::regex;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn top_level_commas(call: &str) -> usize {
    let mut depth = 0_i32;
    let mut commas = 0;
    for c in call.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 1 => commas += 1,
            _ => {}
        }
    }
    commas
}

/// Whether a receiver is not declared, in its method, as a type other than a string builder.
fn is_string_builder(receiver: &str, ancestors: &[&SyntaxNode]) -> bool {
    let declared = declared_type(receiver, ancestors);
    let simple = declared.rsplit('.').next().unwrap_or_default();
    declared.is_empty() || simple == "StringBuilder" || simple == "StringBuffer"
}

/// Two statements in a row that append to the same builder.
pub fn consecutive_appends() -> FindBoxed {
    let append = regex("^(\\w+)\\.append\\((?:[^()]|\\([^()]*\\))*+\\);$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for block in visits(root, &|k| k == "block") {
            let builder = |node: &SyntaxNode| {
                let written = text(node);
                // A builder appends one value, or a slice of three; more arguments mean another API.
                (top_level_commas(&written) <= 2)
                    .then(|| append.captures(&written).map(|found| found.text(1).to_owned()))
                    .flatten()
                    .filter(|receiver| is_string_builder(receiver, &block.ancestors))
            };
            let statements: Vec<&SyntaxNode> = block
                .node
                .children
                .iter()
                .filter(|n| !n.kind.starts_with('\''))
                .collect();
            hits.extend(
                statements
                    .windows(2)
                    .filter(|pair| {
                        builder(pair[0]).is_some() && builder(pair[0]) == builder(pair[1])
                    })
                    .map(|pair| Hit::at(pair[0].span)),
            );
        }
        hits
    })
}
