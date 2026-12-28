//! The form of a docstring: its first word, its quotes, its layout and its indentation.
use crate::domain::syntax::DUNDER_MARKERS_LEN;
use super::shapes::class_name;
use super::docstring::{body, docstring, docstrings, nested_in_function};
use super::helpers::of_kinds;
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text};

/// The shortest line that counts as an underline of a title.
const MIN_UNDERLINE_LENGTH: usize = 3;

type Judge = fn(&str, &SyntaxNode) -> bool;

fn first_line(source: &str) -> &str {
    source.split('\n').next().unwrap_or_default()
}

fn first_word(source: &str) -> &str {
    source.split_whitespace().next().unwrap_or_default()
}

fn is_raw(leaf: &SyntaxNode) -> bool {
    text(leaf)
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .any(|c| c == 'r' || c == 'R')
}

fn starts_with_this(source: &str, _: &SyntaxNode) -> bool {
    first_word(source).eq_ignore_ascii_case("this")
}

/// The operators that assign to the name before them.
const AUGMENTED: [&str; 8] = ["+=", "-=", "*=", "/=", "//=", "%=", "|=", "&="];

/// Whether the docstring opens with code, such as `total = count()`: the first word is assigned.
fn opens_with_assignment(source: &str) -> bool {
    source.split_whitespace().nth(1).is_some_and(|next| next.starts_with('=') || AUGMENTED.contains(&next))
}

fn first_word_lowercase(source: &str, _: &SyntaxNode) -> bool {
    let word = first_word(source);
    word.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && word.chars().all(|c| c.is_ascii_alphabetic())
        && !opens_with_assignment(source)
}

fn surrounded_by_space(source: &str, _: &SyntaxNode) -> bool {
    if source.trim().is_empty() {
        return false;
    }
    if source.contains('\n') {
        let line = first_line(source);
        return !line.trim().is_empty() && line.starts_with([' ', '\t']);
    }
    source.trim() != source
}

fn summary_on_second_line(source: &str, _: &SyntaxNode) -> bool {
    source.contains('\n') && first_line(source).trim().is_empty() && !source.trim().is_empty()
}

fn summary_on_first_line(source: &str, _: &SyntaxNode) -> bool {
    source.contains('\n') && !first_line(source).trim().is_empty()
}

fn spread_over_lines(source: &str, _: &SyntaxNode) -> bool {
    let trimmed = source.trim();
    source.contains('\n') && !trimmed.is_empty() && !trimmed.contains('\n')
}

fn backslash_in_plain_string(source: &str, leaf: &SyntaxNode) -> bool {
    if is_raw(leaf) {
        return false;
    }
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.next().is_some_and(|next| next != '\n') {
            return true;
        }
    }
    false
}

fn no_blank_after_summary(source: &str, _: &SyntaxNode) -> bool {
    let mut lines = source.trim_start().split('\n');
    lines.next();
    lines.next().is_some_and(|line| !line.trim().is_empty() && !is_title_underline(line.trim()))
}

/// The underline of a reStructuredText title: one punctuation character, repeated.
fn is_title_underline(line: &str) -> bool {
    let mut chars = line.chars();
    chars.next().is_some_and(|first| {
        line.len() >= MIN_UNDERLINE_LENGTH && "=-~^\"'`#*+:.".contains(first) && chars.all(|c| c == first)
    })
}

fn closing_quotes_after_text(source: &str, _: &SyntaxNode) -> bool {
    source.contains('\n') && source.rsplit('\n').next().is_some_and(|l| !l.trim().is_empty())
}

fn summary_without_punctuation(source: &str, _: &SyntaxNode) -> bool {
    let summary = first_line(source.trim());
    !summary.is_empty() && !summary.ends_with(['.', '?', '!'])
}

fn tab_indented(source: &str, _: &SyntaxNode) -> bool {
    source.split('\n').skip(1).any(|line| {
        line.chars()
            .take_while(|c| c.is_whitespace())
            .any(|c| c == '\t')
    })
}

fn indents(source: &str) -> Vec<usize> {
    source
        .split('\n')
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.chars().take_while(|c| *c == ' ' || *c == '\t').count())
        .collect()
}

fn under_indented(source: &str, leaf: &SyntaxNode) -> bool {
    let expected = leaf.span.start_column() - 1;
    indents(source).iter().any(|indent| *indent < expected)
}

fn over_indented(source: &str, leaf: &SyntaxNode) -> bool {
    let expected = leaf.span.start_column() - 1;
    let found = indents(source);
    !found.is_empty() && found.iter().all(|indent| *indent > expected)
}

/// The judge of a problem about the form of a docstring, with the kinds of scope it reads.
fn judge(problem: &str) -> Option<Judge> {
    Some(match problem {
        "starts-with-this" => starts_with_this,
        "first-word-lowercase" => first_word_lowercase,
        "surrounding-whitespace" => surrounded_by_space,
        "summary-on-second-line" => summary_on_second_line,
        "summary-on-first-line" => summary_on_first_line,
        "multiline-for-one-line" => spread_over_lines,
        "backslash-in-plain-string" => backslash_in_plain_string,
        "no-blank-after-summary" => no_blank_after_summary,
        "closing-quotes-after-text" => closing_quotes_after_text,
        "summary-without-punctuation" => summary_without_punctuation,
        "tab-indent" => tab_indented,
        "under-indented" => under_indented,
        "over-indented" => over_indented,
        _ => return None,
    })
}

fn signature_in_summary(root: &SyntaxNode) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let doc = docstring(visit.node)?;
            let name = leaves(visit.node).get(1).map(|l| text(l))?;
            let summary = body(doc);
            let line = first_line(summary.trim());
            (line.contains(&format!("{name}(")) && line.contains(')')).then(|| Hit::at(doc.span))
        })
        .collect()
}

fn is_dunder(name: &str) -> bool {
    name.len() > DUNDER_MARKERS_LEN && name.starts_with("__") && name.ends_with("__")
}

fn is_overload(decorated: &SyntaxNode) -> bool {
    decorated
        .children
        .iter()
        .filter(|c| c.kind == "decorator" || c.kind == "decorators")
        .any(|decorators| leaves(decorators).iter().any(|l| text(l) == "overload"))
}

/// A method named `name_is` of a public class, nested in no function, that has no docstring.
fn undocumented_methods(root: &SyntaxNode, name_is: fn(&str) -> bool) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            let name = leaves(v.node).get(1).map(|l| text(l)).unwrap_or_default();
            let classes: Vec<&&SyntaxNode> =
                v.ancestors.iter().filter(|a| a.kind == "classdef").collect();
            name_is(&name)
                && !classes.is_empty()
                && classes
                    .iter()
                    .all(|c| !class_name(c).starts_with('_'))
                    && !nested_in_function(&v.ancestors)
                    && !v.ancestors.iter().any(|a| a.kind == "decorated" && is_overload(a))
                    && docstring(v.node).is_none()
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// The finder of a problem about the form of a docstring, or `None` when the problem is another.
pub fn form_check(problem: &str) -> Option<FindBoxed> {
    match problem {
        "signature-in-summary" => return Some(Box::new(|root, _| signature_in_summary(root))),
        "undocumented-magic-method" => {
            return Some(Box::new(|root, _| {
                undocumented_methods(root, |n| is_dunder(n) && n != "__init__")
            }));
        }
        "undocumented-init" => {
            return Some(Box::new(|root, _| undocumented_methods(root, |n| n == "__init__")));
        }
        _ => {}
    }
    let judged = judge(problem)?;
    Some(Box::new(move |root, _| {
        docstrings(root)
            .into_iter()
            .filter(|leaf| judged(&body(leaf), leaf))
            .map(|leaf| Hit::at(leaf.span))
            .collect()
    }))
}
