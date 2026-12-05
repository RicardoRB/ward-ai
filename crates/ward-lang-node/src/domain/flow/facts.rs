//! What the lowering reads from the top level of a file: the collections only the file writes to
//! (`NodeCollections`), the objects that start empty (`NodeObjectCaches`) and the tables of
//! constants (`NodeFixedTables`).
//!
//! shortcut: the scans are by token and name, so a shadowing local of the same name only makes the
//! proofs stricter; a table is read from the text of its declaration and holds no spread, call or
//! reference.

use super::syntax::statements;
use super::tokens::Tokens;
use crate::domain::syntax::text;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(text: &str) -> JavaRegex {
    JavaRegex::new(text).expect("a file fact pattern")
}

static COLLECTION: LazyLock<JavaRegex> = LazyLock::new(|| {
    pattern(
        "^(?:const|let|var)([A-Za-z_$][\\w$]*)(?::[^=]+)?=(?:null|new(?:Map|Set)(?:<.*>)?\\(\\));?$",
    )
});
static CACHE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^(?:const|let|var)([A-Za-z_$][\\w$]*)(?::[^=]+)?=\\{\\};?$"));
static TABLE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^(?:export)?const([\\w$]+)(?::[^=]+)?=(.+?);?$"));
static STRINGS: LazyLock<JavaRegex> = LazyLock::new(|| pattern("'[^']*'|\"[^\"]*\"|`[^`$]*`"));
static KEYS: LazyLock<JavaRegex> = LazyLock::new(|| pattern("[A-Za-z_$][\\w$]*(?=:)"));
static WORDS: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("new(?:Map|Set)|true|false|null|undefined"));
static IDENTIFIER: LazyLock<JavaRegex> = LazyLock::new(|| pattern("[A-Za-z_$]"));
static SHAPE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("^(?:new(?:Map|Set))?[\\[{(].*[\\]})]$"));

const METHODS: [&str; 8] = [
    "has", "get", "keys", "values", "entries", "delete", "clear", "set",
];
const ENDS: [&str; 3] = [";", "}", ""];

/// The mention of an exported object, which no function contains.
pub(super) const NOWHERE: i64 = -1;

/// The names of the collections that only the file writes to.
pub(super) fn collections(program: &SyntaxNode) -> HashSet<String> {
    let candidates: HashSet<String> = statements(program)
        .into_iter()
        .filter_map(|statement| COLLECTION.whole_captures(&text(statement)))
        .map(|found| found.text(1).to_owned())
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    let tokens = Tokens::of(program);
    let mut closed = candidates.clone();
    for index in 0..tokens.size() {
        let name = tokens.text(index);
        if candidates.contains(name) && tokens.text(index - 1) != "." && !allowed(&tokens, index) {
            closed.remove(name);
        }
    }
    closed
}

fn allowed(tokens: &Tokens<'_>, index: isize) -> bool {
    let before = tokens.text(index - 1);
    let after = tokens.text(index + 1);
    if matches!(before, "const" | "let" | "var") {
        return tokens.text(index - 2) != "export";
    }
    if before == "return" && ENDS.contains(&after) {
        return true;
    }
    if after == "." {
        return METHODS.contains(&tokens.text(index + 2)) && tokens.text(index + 3) == "("
            || tokens.text(index + 2) == "size";
    }
    if matches!(after, "==" | "===" | "!=" | "!==") {
        return tokens.text(index + 2) == "null";
    }
    after == "=" && empty_collection(tokens, index + 2)
}

fn empty_collection(tokens: &Tokens<'_>, from: isize) -> bool {
    if tokens.text(from) == "null" {
        return true;
    }
    if tokens.text(from) != "new" || !matches!(tokens.text(from + 1), "Map" | "Set") {
        return false;
    }
    let mut next = from + 2;
    if tokens.text(next) == "<" {
        let mut depth: isize = 0;
        loop {
            depth += count(tokens.text(next), '<') - count(tokens.text(next), '>');
            next += 1;
            if depth <= 0 || next >= tokens.size() {
                break;
            }
        }
    }
    tokens.text(next) == "(" && tokens.text(next + 1) == ")"
}

fn count(token: &str, mark: char) -> isize {
    isize::try_from(token.chars().filter(|&character| character == mark).count())
        .unwrap_or(isize::MAX)
}

/// The start offset of every mention of each object that starts empty, except its declaration.
pub(super) fn object_caches(program: &SyntaxNode) -> HashMap<String, Vec<i64>> {
    let mut declared: HashMap<String, Span> = HashMap::new();
    for statement in statements(program) {
        if let Some(found) = CACHE.whole_captures(&text(statement)) {
            declared.insert(found.text(1).to_owned(), statement.span);
        }
    }
    if declared.is_empty() {
        return HashMap::new();
    }
    let tokens = Tokens::of(program);
    let mut mentions: HashMap<String, Vec<i64>> = declared
        .keys()
        .map(|name| (name.clone(), Vec::new()))
        .collect();
    for index in 0..tokens.size() {
        let name = tokens.text(index);
        let (Some(statement), Some(leaf)) = (declared.get(name), tokens.leaf(index)) else {
            continue;
        };
        if tokens.text(index - 1) == "." {
            continue;
        }
        let offset = leaf.span.start_offset();
        let inside = offset >= statement.start_offset() && offset < statement.end_offset();
        if !inside {
            mentions
                .entry(name.to_owned())
                .or_default()
                .push(i64::try_from(offset).unwrap_or(i64::MAX));
        } else if tokens.text(index - 2) == "export" {
            mentions.entry(name.to_owned()).or_default().push(NOWHERE);
        }
    }
    mentions
}

/// The names of the constant tables that the top level of the file declares.
pub(super) fn fixed_tables(program: &SyntaxNode) -> HashSet<String> {
    statements(program)
        .into_iter()
        .filter_map(|statement| TABLE.whole_captures(&text(statement)))
        .filter(|found| is_table(found.text(2)))
        .map(|found| found.text(1).to_owned())
        .collect()
}

fn is_table(value: &str) -> bool {
    let bare = replace_all(&STRINGS, value, "0");
    let unkeyed = replace_all(&KEYS, &bare, "0");
    let plain = replace_all(&WORDS, &unkeyed, "0");
    SHAPE.is_whole_match(&bare) && !IDENTIFIER.is_match(&plain)
}

/// `text` with every match of `pattern` replaced, like `Matcher#replaceAll` with a plain string.
pub(super) fn replace_all(pattern: &JavaRegex, text: &str, with: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut last = 0;
    for (start, end) in pattern.find_all(text) {
        out.extend(&chars[last..start]);
        out.push_str(with);
        last = end;
    }
    out.extend(&chars[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_holds_only_literals() {
        assert!(is_table("{a:'x',b:1}"));
        assert!(is_table("newMap([['a',1]])"));
        assert!(!is_table("{a:other}"));
        assert!(!is_table("call()x"));
    }
}
