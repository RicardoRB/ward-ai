//! Signs that tree-sitter needs and the source leaves out. The parse text gets them as insertions,
//! and the tree is edited as if they were deleted again: each stays as an empty node, every other
//! node has its offsets in the source.

use super::code::Code;
use super::loose_names::RESERVED;
use super::separators::default_export_end;
use super::edits::insert;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;

/// The `;` after `export default function () {}` when the next statement stands on its line.
pub(super) fn default_export_semicolon(view: &View, at: usize) -> Vec<Edit> {
    let code = &view.code;
    if code.text(at) != "default" || names_its_export(code, at) {
        return Vec::new();
    }
    let end = default_export_end(code, at).filter(|end| end + 1 < code.tokens.len());
    let joined = end.filter(|end| !code.on_new_line(end + 1) && code.text(end + 1) != ";");
    joined.map(|end| insert(view.end(end), ";")).into_iter().collect()
}

/// A member after a call that a `for` header assigns to: `for (f() in a)`.
pub(super) fn call_target_member(view: &View, at: usize) -> Vec<Edit> {
    if matches!(view.code.text(at), "in" | "of") && follows_call_target(&view.code, at) {
        return vec![insert(view.end(at - 1), "._ ")];
    }
    Vec::new()
}

/// The parentheses of `[(infer U) extends A ? B : C]`.
pub(super) fn checked_infer(view: &View, at: usize) -> Vec<Edit> {
    if view.code.text(at) == "infer" && is_checked_infer(&view.code, at) {
        return vec![insert(view.range(at).start, "("), insert(view.end(at + 1), ")")];
    }
    Vec::new()
}

/// Whether the function or class after `default` has a name: it is a declaration then, and a `;`
/// after it would be a statement of its own.
fn names_its_export(code: &Code, default: usize) -> bool {
    let word = if code.text(default + 1) == "async" { default + 2 } else { default + 1 };
    let name = if code.text(word + 1) == "*" { word + 2 } else { word + 1 };
    code.is_word(name) && !matches!(code.text(name), "extends" | "implements")
}

/// `in` or `of` after a call that is the whole target of a `for` header, valid in sloppy code.
fn follows_call_target(code: &Code, at: usize) -> bool {
    let Some(open) = code.tokens[at].around.filter(|open| code.text(*open) == "(") else {
        return false;
    };
    let is_for = code.before(open, 1) == "for" || code.before(open, 1) == "await" && code.before(open, 2) == "for";
    let in_header = |token: &&super::code::Token| token.around == Some(open);
    let is_loop = is_for && !code.tokens[at..].iter().take_while(|token| Some(token.start) != code.tokens[open].pair.map(|close| code.tokens[close].start)).any(|token| in_header(&token) && token.text == ";");
    is_loop
        && ends_with_call(code, at)
        && code.tokens[open + 1..at].iter().filter(in_header).all(|token| {
            let name = token.text.starts_with(|c: char| c.is_alphabetic() || "_$#.([)]".contains(c));
            name && (token.text == "this" || !RESERVED.contains(&token.text.as_str()))
        })
}

/// Whether the token before `at` closes the arguments of a call, perhaps in parentheses: `(f())`.
fn ends_with_call(code: &Code, at: usize) -> bool {
    let close = at - 1;
    let Some(open) = code.tokens[close].pair.filter(|_| code.text(close) == ")") else {
        return false;
    };
    let called = open > 0 && (code.is_word(open - 1) && code.before(open, 1) != "for" || matches!(code.before(open, 1), ")" | "]"));
    called || ends_with_call(code, close)
}

/// `infer U` before `extends A ? B : C`, where TypeScript reads a conditional type that checks
/// `infer U`. After the `extends` of another conditional type, `extends A` is its constraint.
fn is_checked_infer(code: &Code, at: usize) -> bool {
    let extends = at + 2;
    if !code.is_word(at + 1) || code.text(extends) != "extends" {
        return false;
    }
    let mut before = std::iter::successors(code.sibling_before(at), |before| code.sibling_before(*before));
    let boundary = before.find(|word| matches!(code.text(*word), "extends" | ">" | "," | "<" | ":" | "?" | "=" | "=>" | ";"));
    if boundary.is_some_and(|word| matches!(code.text(word), "extends" | ">")) {
        return false;
    }
    let mut depth = 0_usize;
    for next in extends + 1..code.tokens.len() {
        let text = code.text(next);
        if code.tokens[next].around != code.tokens[at].around {
            // Inside brackets of the constraint; the bracket that closes the tuple ends the loop.
            if code.tokens[at].around.is_some_and(|open| code.tokens[open].pair == Some(next)) {
                return false;
            }
            continue;
        }
        match text {
            "<" => depth += 1,
            _ if text.starts_with('>') => depth = depth.saturating_sub(text.len()),
            "?" if depth == 0 => return !matches!(code.text(next + 1), ":" | "]" | ")" | "}" | "," | ";" | ">"),
            "," | ";" if depth == 0 => return false,
            _ => {}
        }
    }
    false
}
