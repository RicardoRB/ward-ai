//! The whitespace between two tokens, as `SwiftGaps` decides it: a space, nothing, a break, or a
//! break inside a bracket list.

use super::source::{Source, Tk};
use super::tokens::{self, KEYWORDS, POSTFIX};
use ward_analysis_engine::domain::format::Document;

#[derive(Clone, Copy)]
enum Spacing {
    Space,
    None,
    Keep,
}

/// The break of a gap with source line breaks: blank lines are kept up to the maximum.
pub(super) fn newlines(newlines: usize, max_blank_lines: usize) -> Document {
    let blank = (newlines - 1).min(max_blank_lines);
    let mut parts: Vec<Document> = (0..blank).map(|_| Document::text("\n")).collect();
    parts.push(Document::hard_line());
    Document::concat(parts)
}

/// The gap inside a bracket list that may break.
pub(super) fn group_gap(
    src: &Source,
    pair: (Option<&Tk>, &Tk, &Tk),
    between: &str,
    first_in_group: bool,
) -> Document {
    if first_in_group {
        return Document::soft_line();
    }
    if pair.1.text == "," {
        return Document::line();
    }
    space(src, pair, between)
}

/// The spacing on one line, decided by the token pair.
pub(super) fn space(src: &Source, pair: (Option<&Tk>, &Tk, &Tk), between: &str) -> Document {
    let spacing = kept(src, pair, between)
        .or_else(|| closing(src, pair, between))
        .or_else(|| opening(pair.1, pair.2))
        .unwrap_or_else(|| operator(src, pair));
    match spacing {
        Spacing::Space => Document::text(" "),
        Spacing::None => Document::concat(Vec::new()),
        Spacing::Keep if between.is_empty() => Document::concat(Vec::new()),
        Spacing::Keep => Document::text(" "),
    }
}

/// A space the code needs or reads better with: after the postfix range of `0... {`, and between
/// the argument of an attribute and the function type it applies to.
fn kept(src: &Source, (before, previous, token): (Option<&Tk>, &Tk, &Tk), between: &str) -> Option<Spacing> {
    let text = token.text.as_str();
    let after_range = tokens::ends_range(before, previous) && tokens::is_postfix_range(src, previous);
    let after_argument = text == "("
        && previous.text == ")"
        && before.is_some_and(|word| matches!(word.text.as_str(), "nonsending" | "any"));
    (!between.is_empty() && !matches!(text, ")" | "]" | "," | ";" | ".") && (after_range || after_argument))
        .then_some(Spacing::Space)
}

fn closing(src: &Source, (before, previous, token): (Option<&Tk>, &Tk, &Tk), between: &str) -> Option<Spacing> {
    let text = token.text.as_str();
    if (between.is_empty() && tokens::is_glued_operator(previous, text))
        || (tokens::ends_range(before, previous) && text != ".")
        || matches!(text, ")" | "]" | "," | ";")
        || matches!(previous.text.as_str(), "(" | "[")
        || (between.is_empty() && tokens::closes_after_mark(previous, text))
        || tokens::is_prefix(src, before, previous)
    {
        return Some(Spacing::None);
    }
    let operand_end = tokens::is_operand_end(src, Some(previous))
        && !tokens::ends_binary(src, before, previous)
        && !tokens::is_keyword_mark(before, previous);
    access(src, previous, token, between, operand_end)
}

fn access(src: &Source, previous: &Tk, token: &Tk, between: &str, operand_end: bool) -> Option<Spacing> {
    let prev = previous.text.as_str();
    let text = token.text.as_str();
    if text == "." && prev == "\\" {
        return Some(Spacing::None);
    }
    if text == "." {
        return Some(dot(src, (prev, token), between, operand_end));
    }
    if prev == "." {
        return Some(Spacing::None);
    }
    if matches!(text, "(" | "[") {
        return Some(bracket(prev, between, operand_end));
    }
    POSTFIX.contains(&text).then(|| postfix(src, previous, token, between))
}

/// The spacing before a `.`.
fn dot(src: &Source, (prev, token): (&str, &Tk), between: &str, operand_end: bool) -> Spacing {
    if !between.is_empty() && (tokens::starts_dot_operator(src, token) || tokens::starts_range_before_member(src, token)) {
        Spacing::Space
    } else if prev == "}" {
        Spacing::Keep
    } else if operand_end {
        Spacing::None
    } else {
        Spacing::Space
    }
}

/// The spacing before a `(` or `[`: none when it opens a call or a subscript.
fn bracket(prev: &str, between: &str, operand_end: bool) -> Spacing {
    let callee = operand_end || (prev.starts_with('#') && prev.chars().count() > 1) || (prev == ">" && between.is_empty());
    if callee { Spacing::None } else { Spacing::Space }
}

/// The spacing before a postfix operator.
fn postfix(src: &Source, previous: &Tk, token: &Tk, between: &str) -> Spacing {
    let operand = tokens::is_operand_end(src, Some(previous)) || previous.text == "}";
    let attached = (operand && between.is_empty()) || tokens::is_keyword_mark(Some(previous), token);
    if attached { Spacing::None } else { Spacing::Space }
}

fn opening(previous: &Tk, token: &Tk) -> Option<Spacing> {
    let prev = previous.text.as_str();
    let spaced = prev == ","
        || prev == ":"
        || (POSTFIX.contains(&prev) && token.text != ":")
        || (KEYWORDS.contains(&prev) && token.text != ":")
        || token.text == "{";
    spaced.then_some(Spacing::Space)
}

fn operator(src: &Source, (before, previous, token): (Option<&Tk>, &Tk, &Tk)) -> Spacing {
    if tokens::is_binary_at(src, Some(previous), &token.text) {
        return Spacing::Space;
    }
    let after_binary = tokens::ends_binary(src, before, previous)
        && !tokens::has_no_left_operand(src, before, previous);
    if after_binary { Spacing::Space } else { Spacing::Keep }
}
