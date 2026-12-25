//! Signs that tree-sitter needs and the source leaves out. The parse text gets them, and the tree is
//! then edited as if they were deleted again: each stays as an empty node, every other node has its
//! offsets in the source.

use super::code::Code;
use super::loose_names::RESERVED;
use super::separators::default_export_end;
use tree_sitter::{InputEdit, Parser, Point, Tree};

/// `text` goes before the byte `at` of the source.
struct Addition {
    at: usize,
    text: &'static str,
}

/// Parses `source` with the signs it leaves out: a `;` after `export default function () {}`, a
/// member after a call that a `for` header assigns to (`for (f() in a)`), and the parentheses of
/// `[(infer U) extends A ? B : C]`. `None` when it needs none.
pub(in crate::infrastructure::typescript) fn parse_with_additions(parser: &mut Parser, source: &str) -> Option<Tree> {
    let additions = additions(source);
    if additions.is_empty() {
        return None;
    }
    let mut whole = String::with_capacity(source.len());
    let mut from = 0;
    for addition in &additions {
        whole.push_str(&source[from..addition.at]);
        whole.push_str(addition.text);
        from = addition.at;
    }
    whole.push_str(&source[from..]);
    let mut tree = parser.parse(&whole, None)?;
    for addition in &additions {
        // The builder reads byte offsets only, so the edit names no rows.
        let point = Point::new(0, addition.at);
        tree.edit(&InputEdit {
            start_byte: addition.at,
            old_end_byte: addition.at + addition.text.len(),
            new_end_byte: addition.at,
            start_position: point,
            old_end_position: Point::new(0, addition.at + addition.text.len()),
            new_end_position: point,
        });
    }
    Some(tree)
}

fn additions(source: &str) -> Vec<Addition> {
    let code = Code::of(&source.chars().collect::<Vec<char>>());
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for at in 0..code.tokens.len() {
        match code.text(at) {
            "default" if !names_its_export(&code, at) => {
                let end = default_export_end(&code, at).filter(|end| end + 1 < code.tokens.len());
                let joined = end.filter(|end| !code.on_new_line(end + 1) && code.text(end + 1) != ";");
                found.extend(joined.map(|end| (code.tokens[end].stop, ";")));
            }
            "in" | "of" if follows_call_target(&code, at) => found.push((code.tokens[at - 1].stop, "._ ")),
            "infer" if is_checked_infer(&code, at) => {
                found.push((code.tokens[at].start, "("));
                found.push((code.tokens[at + 1].stop, ")"));
            }
            _ => {}
        }
    }
    found.sort_unstable();
    let mut bytes = source.char_indices().map(|(byte, _)| byte).chain([source.len()]).enumerate();
    found
        .into_iter()
        .filter_map(|(char_index, text)| Some(Addition { at: bytes.find(|(index, _)| *index == char_index)?.1, text }))
        .collect()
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
