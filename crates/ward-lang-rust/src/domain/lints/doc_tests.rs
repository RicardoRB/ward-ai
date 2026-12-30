//! Test attributes written in a documentation example. An example that rustdoc does not run, and a block of another
//! language, cannot hold a test that silently never runs.
use super::Found;
use super::doc_sections::{doc_runs, visit_siblings};
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The words of a fence that keep its block a Rust example that rustdoc runs.
const RUN_WORDS: [&str; 9] = [
    "rust",
    "should_panic",
    "test_harness",
    "standalone_crate",
    "edition2015",
    "edition2018",
    "edition2021",
    "edition2024",
    "",
];

/// The fewest ticks or tildes that open a block.
const FENCE_MARKS: usize = 3;

/// A line of a line doc comment that starts with `#[test]`, outside a block that is not run.
pub(super) fn test_attr_in_doctest(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings) {
            attributes_of_run(&run, &mut found);
        }
    });
    found
}

fn attributes_of_run(run: &[&SyntaxNode], found: &mut Vec<Found>) {
    // Whether the open block is run, or `None` outside a block.
    let mut block: Option<bool> = None;
    for comment in run {
        let written = text(comment);
        let Some(body) = written.strip_prefix("///").or_else(|| written.strip_prefix("//!")) else {
            continue;
        };
        let line = body.trim_start();
        if let Some(info) = fence_info(line) {
            block = block.map_or_else(|| Some(is_run(info)), |_| None);
        } else if block != Some(false) && line.starts_with("#[test]") {
            found.push(Found::unsure(comment.span));
        }
    }
}

/// What follows the ticks or tildes of a line that opens or closes a block.
fn fence_info(line: &str) -> Option<&str> {
    ['`', '~'].into_iter().find_map(|mark| {
        let info = line.trim_start_matches(mark);
        (line.len() - info.len() >= FENCE_MARKS).then_some(info)
    })
}

/// Whether rustdoc runs a block with this info string: not when it says `ignore`, `no_run` or `compile_fail`, nor
/// when it names another language and not `rust`.
fn is_run(info: &str) -> bool {
    let words: Vec<&str> = info.split([',', ' ', '\t']).map(str::trim).collect();
    let held_back = words
        .iter()
        .any(|word| matches!(*word, "no_run" | "compile_fail") || word.starts_with("ignore"));
    !held_back && (words.contains(&"rust") || words.iter().all(|word| RUN_WORDS.contains(word)))
}
