//! Doc comments that lack a section the function needs, state one it does not need, or stand apart from their item.
use super::Found;
use crate::domain::trees::{child, children, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The pieces of a method call: the dot, the method and its opening parenthesis.
const METHOD_CALL_PARTS: usize = 3;

/// Macros that panic.
const PANIC_MACROS: [&str; 7] = ["panic", "unreachable", "todo", "unimplemented", "assert", "assert_eq", "assert_ne"];
/// Methods that panic.
const PANIC_METHODS: [&str; 4] = ["unwrap", "expect", "unwrap_err", "expect_err"];

/// The nodes that a doc comment can document.
const OWNERS: [&str; 6] = ["item", "associatedItem", "structField", "structFields", "enumItem", "enumItems"];

/// What a section check asks of a public function.
struct Section {
    heading: &'static str,
    needed: fn(&SyntaxNode) -> Option<Found>,
}

pub(super) fn missing_safety_doc(root: &SyntaxNode) -> Vec<Found> {
    sections(root, &Section { heading: "safety", needed: |f| unsafe_function(f).then(|| Found::sure(f.span)) })
}

pub(super) fn missing_errors_doc(root: &SyntaxNode) -> Vec<Found> {
    sections(root, &Section { heading: "errors", needed: |f| returns_result(f).then(|| Found::sure(f.span)) })
}

pub(super) fn missing_panics_doc(root: &SyntaxNode) -> Vec<Found> {
    sections(root, &Section { heading: "panics", needed: |f| panics(f).then(|| Found::unsure(f.span)) })
}

pub(super) fn unnecessary_safety_doc(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    for (function, docs) in public_functions(root) {
        if !unsafe_function(function) && has_heading(&docs, "safety") {
            found.push(Found::sure(function.span));
        }
    }
    found
}

pub(super) fn empty_line_after_doc_comments(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for pair in siblings.windows(2) {
            let (doc, next) = (pair[0], pair[1]);
            let owner = OWNERS.contains(&next.kind.as_str());
            if is_doc(doc) && owner && next.span.start_line() > doc.span.end_line() + 1 {
                found.push(Found::sure(doc.span));
            }
        }
    });
    found
}

pub(super) fn empty_line_after_outer_attr(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for pair in siblings.windows(2) {
            let (attribute, next) = (pair[0], pair[1]);
            if attribute.kind == "outerAttribute" && next.span.start_line() > attribute.span.end_line() + 1 {
                found.push(Found::sure(attribute.span));
            }
        }
    });
    found
}

pub(super) fn empty_docs(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings) {
            if run.iter().all(|c| doc_lines(c).iter().all(String::is_empty)) {
                found.push(Found::sure(run[0].span));
            }
        }
    });
    found
}

fn sections(root: &SyntaxNode, section: &Section) -> Vec<Found> {
    let mut found = Vec::new();
    for (function, docs) in public_functions(root) {
        if !has_heading(&docs, section.heading) {
            found.extend((section.needed)(function));
        }
    }
    found
}

/// The public functions that are free or in an inherent impl and outside test code, with the doc lines of each.
fn public_functions(root: &SyntaxNode) -> Vec<(&SyntaxNode, Vec<String>)> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, Vec<String>)>) {
    let owner = matches!(node.kind.as_str(), "crate" | "inherentImpl" | "module");
    for (index, member) in node.children.iter().enumerate() {
        let item = ["item", "associatedItem"].contains(&member.kind.as_str());
        if item && (test_code(member) || private_module(member)) {
            continue;
        }
        if owner
            && item
            && let Some(function) = public_function(member)
        {
            found.push((function, docs_before(&node.children[..index])));
        }
        collect(member, found);
    }
}

/// A module without the `pub` keyword, whose items cannot be reached from outside.
fn private_module(member: &SyntaxNode) -> bool {
    child(member, "visItem").is_some_and(|v| {
        child(v, "module").is_some() && child(v, "visibility").is_none_or(|vis| text(vis) != "pub")
    })
}

fn public_function(member: &SyntaxNode) -> Option<&SyntaxNode> {
    let (visibility, function) = match child(member, "visItem") {
        Some(visible) => (child(visible, "visibility")?, child(visible, "function_")?),
        None => (child(member, "visibility")?, child(member, "function_")?),
    };
    (text(visibility) == "pub").then_some(function)
}

fn test_code(member: &SyntaxNode) -> bool {
    children(member, "outerAttribute").any(|a| {
        let spelled = text(a);
        spelled.starts_with("#[cfg(test") || spelled == "#[test]"
    })
}

/// The doc lines of the comments that stand right before the member at the end of `before`.
fn docs_before(before: &[SyntaxNode]) -> Vec<String> {
    let run = before.iter().rev().take_while(|c| c.kind == "comment");
    run.filter(|c| is_doc(c)).flat_map(doc_lines).collect()
}

pub(super) fn is_doc(node: &SyntaxNode) -> bool {
    if node.kind != "comment" {
        return false;
    }
    let comment = text(node);
    let outer = comment.strip_prefix("///").is_some_and(|rest| !rest.starts_with('/'));
    let block = comment.strip_prefix("/**").is_some_and(|rest| !rest.starts_with(['*', '/']));
    outer || block
}

fn is_inner_doc(node: &SyntaxNode) -> bool {
    node.kind == "comment" && text(node).starts_with("//!")
}

/// The lines of a doc comment without their markers and indentation.
fn doc_lines(comment: &SyntaxNode) -> Vec<String> {
    let full = text(comment);
    let marked = full.strip_prefix("///").or_else(|| full.strip_prefix("//!"));
    let body = marked.or_else(|| full.strip_prefix("/**")).unwrap_or(&full);
    let body = body.trim_end_matches("*/");
    body.lines().map(|l| l.trim().trim_start_matches('*').trim().to_owned()).collect()
}

fn has_heading(lines: &[String], heading: &str) -> bool {
    lines.iter().any(|line| {
        line.starts_with('#') && line.trim_start_matches('#').trim().to_ascii_lowercase().starts_with(heading)
    })
}

fn unsafe_function(function: &SyntaxNode) -> bool {
    child(function, "functionQualifiers").is_some_and(|q| text(q).contains("unsafe"))
}

fn returns_result(function: &SyntaxNode) -> bool {
    child(function, "functionReturnType").is_some_and(|r| {
        let written = text(r);
        let bare = written.trim_start_matches("->").split('<').next().unwrap_or_default().to_owned();
        bare.rsplit("::").next() == Some("Result")
    })
}

fn panics(function: &SyntaxNode) -> bool {
    child(function, "blockExpression").is_some_and(panics_in)
}

fn panics_in(node: &SyntaxNode) -> bool {
    if ["function_", "closureExpression"].contains(&node.kind.as_str()) {
        return false;
    }
    let macro_call = ["macroInvocation", "macroInvocationSemi"].contains(&node.kind.as_str())
        && find(node, "identifier").is_some_and(|i| PANIC_MACROS.contains(&text(i).as_str()));
    macro_call || method_call(node) || node.children.iter().any(panics_in)
}

/// A call `.unwrap(` or `.expect(` written as an expression of `node`.
fn method_call(node: &SyntaxNode) -> bool {
    node.kind == "expression"
        && node.children.windows(METHOD_CALL_PARTS).any(|w| {
            w[0].kind == "'.'"
                && w[1].kind == "pathExprSegment"
                && PANIC_METHODS.contains(&text(&w[1]).as_str())
                && w[2].kind == "'('"
        })
}

/// Calls `visit` with the children of every node, in source order.
pub(super) fn visit_siblings<'a>(node: &'a SyntaxNode, visit: &mut impl FnMut(&[&'a SyntaxNode])) {
    let all: Vec<&SyntaxNode> = node.children.iter().collect();
    visit(&all);
    node.children.iter().for_each(|c| visit_siblings(c, visit));
}

/// The runs of doc comments on consecutive lines.
pub(super) fn doc_runs<'a>(siblings: &[&'a SyntaxNode]) -> Vec<Vec<&'a SyntaxNode>> {
    let mut runs: Vec<Vec<&SyntaxNode>> = Vec::new();
    for comment in siblings.iter().copied().filter(|c| is_doc(c) || is_inner_doc(c)) {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|l| l.span.end_line() + 1 == comment.span.start_line()) => {
                run.push(comment);
            }
            _ => runs.push(vec![comment]),
        }
    }
    runs
}

/// The longest first paragraph, in characters, that a doc comment may have when other paragraphs follow it.
const LONGEST_FIRST_PARAGRAPH: usize = 200;

/// Doc comments whose first paragraph is long and followed by more paragraphs, so the summary is not a short line.
pub(super) fn too_long_first_doc_paragraph(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings).iter().filter(|run| is_doc(run[0])) {
            let lines = run_lines(run);
            let paragraphs = paragraphs(&lines);
            let long = paragraphs.first().is_some_and(|first| first.chars().count() > LONGEST_FIRST_PARAGRAPH);
            if long && paragraphs.len() > 1 && !lines.first().is_some_and(|l| l.starts_with("```")) {
                found.push(Found::sure(run[0].span));
            }
        }
    });
    found
}

/// The lines of a run of doc comments; a comment with no text, `///` alone, is an empty line.
fn run_lines(run: &[&SyntaxNode]) -> Vec<String> {
    run.iter()
        .flat_map(|comment| {
            let lines = doc_lines(comment);
            if lines.is_empty() { vec![String::new()] } else { lines }
        })
        .collect()
}

/// The blocks of text that blank lines separate, each as one line.
fn paragraphs(lines: &[String]) -> Vec<String> {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut open = false;
    for line in lines {
        if line.is_empty() {
            open = false;
        } else if open {
            if let Some(last) = paragraphs.last_mut() {
                last.push(' ');
                last.push_str(line);
            }
        } else {
            paragraphs.push(line.clone());
            open = true;
        }
    }
    paragraphs
}

/// Doc comments with a paragraph of plain text whose last character is not a sentence end.
pub(super) fn doc_paragraphs_missing_punctuation(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings).iter().filter(|run| is_doc(run[0])) {
            let lines = run_lines(run);
            if prose_paragraphs(&lines).iter().any(|p| !p.ends_with(['.', '!', '?', ':', '…'])) {
                found.push(Found::sure(run[0].span));
            }
        }
    });
    found
}

/// The paragraphs of plain text: lists, headings, tables, quotes, links and fenced code are left out.
fn prose_paragraphs(lines: &[String]) -> Vec<String> {
    let mut fenced = false;
    let mut kept: Vec<String> = Vec::new();
    for line in lines {
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            kept.push(String::new());
        } else if fenced || !is_plain(line) {
            kept.push(String::new());
        } else {
            kept.push(line.clone());
        }
    }
    paragraphs(&kept)
}

fn is_plain(line: &str) -> bool {
    let marked = line.starts_with(['#', '-', '*', '+', '|', '>', '<', '[', '`']);
    let numbered = line.split_once('.').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    !marked && !numbered && !line.starts_with("    ")
}
