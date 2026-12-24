//! C# forms tree-sitter-c-sharp 0.24 does not parse, rewritten to forms of the same length that it
//! does, deciding on tokens so that no comment or string is touched. The shaped tree takes its
//! token text from the original source, which tells the builder what was written.

use tree_sitter::{Node, Parser};

/// The words a tuple type of a pattern or a conversion, not a call, may follow directly.
const BEFORE_A_TYPE: [&str; 6] = ["is", "as", "not", "case", "or", "and"];

/// The tokens a declaration may follow: the end of what stands before it, or one of the struct
/// modifiers of a union and `partial`.
const BEFORE_A_UNION: [&str; 13] = [
    ";", "{", "}", "]", "public", "private", "protected", "internal", "file", "new", "unsafe",
    "readonly", "partial",
];

/// The tokens of a file without its comments, as the parser read them.
struct Tokens<'a> {
    words: Vec<&'a str>,
    spans: &'a [(usize, usize)],
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str, spans: &'a [(usize, usize)]) -> Self {
        let words = spans.iter().map(|&(start, end)| &text[start..end]).collect();
        Self { words, spans }
    }

    fn at(&self, index: usize) -> &str {
        self.words.get(index).copied().unwrap_or_default()
    }

    /// The token that closes the bracket at `open`.
    fn closing(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        for (index, word) in self.words.iter().enumerate().skip(open) {
            if matches!(*word, ";" | "{" | "}") {
                return None;
            }
            depth += nesting(word);
            if depth == 0 {
                return Some(index);
            }
        }
        None
    }
}

/// How many brackets a token opens, less those it closes.
fn nesting(word: &str) -> i32 {
    match word {
        "(" | "<" | "[" => 1,
        ")" | ">" | "]" => -1,
        ">>" => -2,
        _ => 0,
    }
}

fn is_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '@')
}

/// `text` with each C# 15 union written as a class and each tuple type before `[]` as a name, or
/// none when it has neither. `spans` are the tokens of `text`.
pub(super) fn rewrite(text: &str, spans: &[(usize, usize)]) -> Option<String> {
    let tokens = Tokens::new(text, spans);
    let mut out = text.as_bytes().to_vec();
    swap_unions(&tokens, &mut out);
    name_tuple_arrays(&tokens, &mut out);
    (out != text.as_bytes()).then(|| String::from_utf8(out).ok()).flatten()
}

/// Each `union Name<T>(A, B) : I` written as `class Name<T>:A, B , I`.
fn swap_unions(tokens: &Tokens, out: &mut [u8]) {
    for at in 0..tokens.words.len() {
        let Some((open, close)) = union_cases(tokens, at) else {
            continue;
        };
        let start = tokens.spans[at].0;
        out[start..start + "union".len()].copy_from_slice(b"class");
        out[tokens.spans[open].0] = b':';
        out[tokens.spans[close].0] = b' ';
        if tokens.at(close + 1) == ":" {
            out[tokens.spans[close + 1].0] = b',';
        }
    }
}

/// The parentheses of the case list of the union declared at token `at`. The list holds types
/// alone, which no parameter list of a method that returns a type named `union` does.
fn union_cases(tokens: &Tokens, at: usize) -> Option<(usize, usize)> {
    let starts = at == 0 || BEFORE_A_UNION.contains(&tokens.at(at - 1));
    let name = tokens.at(at + 1);
    if tokens.at(at) != "union" || !starts || !is_name(name) || matches!(name, "is" | "as") {
        return None;
    }
    let mut open = at + 2;
    if tokens.at(open) == "<" {
        open = tokens.closing(open)? + 1;
    }
    if tokens.at(open) != "(" {
        return None;
    }
    let close = tokens.closing(open)?;
    let ends = matches!(tokens.at(close + 1), ";" | "{" | ":" | "where");
    (ends && types_alone(&tokens.words[open + 1..close])).then_some((open, close))
}

/// Whether each element of a list is one type: outside brackets a name starts the element or
/// follows the `.` or `::` of a qualified name, so no element is a type and a name.
fn types_alone(list: &[&str]) -> bool {
    let (mut depth, mut previous) = (0, ",");
    for &word in list {
        let fits = match word {
            "," => previous != ",",
            "." | "::" | "?" | "*" | "<" | "[" => previous != ",",
            "(" => true,
            _ => is_name(word) && word != "__arglist" && matches!(previous, "," | "." | "::"),
        };
        if depth == 0 && !fits {
            return false;
        }
        depth += nesting(word);
        if depth == 0 {
            previous = word;
        }
    }
    !matches!(previous, "," | "." | "::")
}

/// Each tuple type in `(A, B)[]` and `(A, B)?[]` where a pattern or a type may stand written as
/// the name `T`: the other tokens of the tuple are blanked, so comments and line breaks stay.
fn name_tuple_arrays(tokens: &Tokens, out: &mut [u8]) {
    for close in 0..tokens.words.len() {
        if tokens.at(close) != ")" || !opens_array(tokens, close + 1) {
            continue;
        }
        let Some(open) = tuple_open(tokens, close) else {
            continue;
        };
        for &(start, end) in &tokens.spans[open..=close] {
            out[start..end].fill(b' ');
        }
        out[tokens.spans[open].0] = b'T';
    }
}

/// Whether `[]`, `[,]` or one of them after `?` starts at token `at`.
fn opens_array(tokens: &Tokens, mut at: usize) -> bool {
    if tokens.at(at) == "?" {
        at += 1;
    }
    if tokens.at(at) != "[" {
        return false;
    }
    at += 1;
    while tokens.at(at) == "," {
        at += 1;
    }
    tokens.at(at) == "]"
}

/// The `(` of the tuple type that ends at `close`: a list of two or more that no name precedes.
fn tuple_open(tokens: &Tokens, close: usize) -> Option<usize> {
    let (mut depth, mut elements) = (0, 1);
    for at in (0..=close).rev() {
        let word = tokens.at(at);
        if matches!(word, ";" | "{" | "}" | "=>") {
            return None;
        }
        depth -= nesting(word);
        if depth == 1 && word == "," {
            let empty = matches!(tokens.at(at - 1), "(" | ",") || tokens.at(at + 1) == ")";
            if empty {
                return None;
            }
            elements += 1;
        }
        if depth == 0 {
            let typed = word == "(" && elements > 1 && (at == 0 || !ends_a_value(tokens.at(at - 1)));
            return typed.then_some(at);
        }
    }
    None
}

/// Whether the parentheses after `word` are the arguments of what it names.
fn ends_a_value(word: &str) -> bool {
    matches!(word, ">" | ">>" | ")" | "]") || (is_name(word) && !BEFORE_A_TYPE.contains(&word))
}

/// The tuple type that starts at `start` of `text` and was parsed as a name, with `end` the start
/// of the token after it: the file is parsed again with all but the tuple blank, so every position
/// stays.
pub(super) fn with_tuple_type<T>(text: &str, start: usize, end: usize, build: impl FnOnce(Node) -> T) -> Option<T> {
    let mut alone: Vec<u8> = text[..start]
        .bytes()
        .map(|b| if b == b'\n' || b == b'\r' { b } else { b' ' })
        .collect();
    alone.extend_from_slice(&text.as_bytes()[start..end]);
    alone.extend_from_slice(b" x;");
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_c_sharp::LANGUAGE.into()).ok()?;
    let tree = parser.parse(&alone, None)?;
    let mut node = tree.root_node().descendant_for_byte_range(start, start + 1)?;
    while node.kind() != "tuple_type" {
        node = node.parent()?;
    }
    Some(build(node))
}
