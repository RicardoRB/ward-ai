//! The `use` declarations of a source text, flattened to one path each: groups, nested groups,
//! `self` and renames are resolved, so `use crate::{a::{b, c as d}, e}` gives `crate::a::b`,
//! `crate::a::c` (named `d`) and `crate::e`.

use super::boundaries::is_ident;

/// One imported path and the name it is bound to.
pub(crate) struct Import {
    pub(crate) path: Vec<String>,
    pub(crate) name: String,
}

/// The keyword that opens an import, with the space after it.
const USE_KEYWORD: [char; 4] = ['u', 's', 'e', ' '];

/// The imports of `code`, which is source text without comments and string contents.
pub(crate) fn imports(code: &str) -> Vec<Import> {
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at + USE_KEYWORD.len() <= chars.len() {
        let starts = chars[at..at + USE_KEYWORD.len()] == USE_KEYWORD && !at.checked_sub(1).is_some_and(|p| is_ident(chars[p]));
        if starts {
            at += USE_KEYWORD.len();
            tree(&chars, &mut at, &[], &mut found);
        } else {
            at += 1;
        }
    }
    found
}

fn skip_space(chars: &[char], at: &mut usize) {
    while chars.get(*at).is_some_and(|c| c.is_whitespace()) {
        *at += 1;
    }
}

fn word(chars: &[char], at: &mut usize) -> String {
    skip_space(chars, at);
    let start = *at;
    if chars.get(*at) == Some(&'*') {
        *at += 1;
    }
    while chars.get(*at).is_some_and(|c| is_ident(*c)) {
        *at += 1;
    }
    chars[start..*at].iter().collect()
}

fn eat(chars: &[char], at: &mut usize, text: &str) -> bool {
    skip_space(chars, at);
    let want: Vec<char> = text.chars().collect();
    let hit = chars.get(*at..*at + want.len()) == Some(&want[..]);
    if hit {
        *at += want.len();
    }
    hit
}

/// Reads one use tree after `prefix`: a path, optionally followed by a group or `as name`.
fn tree(chars: &[char], at: &mut usize, prefix: &[String], out: &mut Vec<Import>) {
    if eat(chars, at, "{") {
        loop {
            tree(chars, at, prefix, out);
            if !eat(chars, at, ",") {
                break;
            }
            skip_space(chars, at);
            if chars.get(*at) == Some(&'}') {
                break;
            }
        }
        eat(chars, at, "}");
        return;
    }
    let mut path = prefix.to_vec();
    loop {
        let segment = word(chars, at);
        if segment.is_empty() {
            return;
        }
        path.push(segment);
        if !eat(chars, at, "::") {
            break;
        }
        skip_space(chars, at);
        if chars.get(*at) == Some(&'{') {
            tree(chars, at, &path, out);
            return;
        }
    }
    let mut name = path.last().cloned().unwrap_or_default();
    if path.last().is_some_and(|s| s == "self") {
        path.pop();
        name = path.last().cloned().unwrap_or_default();
    }
    let checkpoint = *at;
    if word(chars, at) == "as" {
        name = word(chars, at);
    } else {
        *at = checkpoint;
    }
    out.push(Import { path, name });
}
