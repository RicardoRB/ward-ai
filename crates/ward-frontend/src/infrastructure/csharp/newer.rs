//! C# forms tree-sitter-c-sharp 0.24 does not parse, rewritten to forms of the same length that it
//! does, deciding on tokens so that no comment or string is touched. The shaped tree takes its
//! token text from the original source, which tells the builder what was written.

use super::lexer::Tokens;
use ward_frontend_core::infrastructure::repair::Edit;
use tree_sitter::{Node, Parser};

/// The words a tuple type of a pattern or a conversion, not a call, may follow directly.
const BEFORE_A_TYPE: [&str; 6] = ["is", "as", "not", "case", "or", "and"];

/// The tokens a declaration may follow: the end of what stands before it, or one of the struct
/// modifiers of a union and `partial`.
const BEFORE_A_UNION: [&str; 13] = [
    ";", "{", "}", "]", "public", "private", "protected", "internal", "file", "new", "unsafe",
    "readonly", "partial",
];

/// The words that open a block of declarations when a name follows them.
const DECLARING: [&str; 7] = ["class", "struct", "interface", "record", "namespace", "extension", "union"];

/// The token that closes the bracket at `open`.
fn closing(tokens: &Tokens, open: usize) -> Option<usize> {
    let mut depth = 0;
    for index in open..tokens.count() {
        let word = tokens.at(index);
        if matches!(word, ";" | "{" | "}") {
            return None;
        }
        depth += nesting(word);
        if depth == 0 {
            return Some(index);
        }
    }
    None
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

/// An overwrite of token `at`.
fn over(tokens: &Tokens, at: usize, with: String) -> Edit {
    let start = tokens.span(at).0;
    Edit { range: start..start + with.len(), replacement: with }
}

/// The union declared at token `at` written as a class: `union Name<T>(A, B) : I` as
/// `class Name<T>:A, B , I`.
pub(super) fn union_as_class(tokens: &Tokens, at: usize) -> Vec<Edit> {
    let Some((open, close)) = union_cases(tokens, at) else {
        return Vec::new();
    };
    let mut edits = vec![
        over(tokens, at, "class".to_owned()),
        over(tokens, open, ":".to_owned()),
        over(tokens, close, " ".to_owned()),
    ];
    if tokens.at(close + 1) == ":" {
        edits.push(over(tokens, close + 1, ",".to_owned()));
    }
    edits
}

/// Whether the union at token `at` has no base list and only names as its cases: tree-sitter
/// reads that one without an error, as a method whose parameters have no type.
pub(super) fn reads_as_a_method(tokens: &Tokens, at: usize) -> bool {
    union_cases(tokens, at).is_some_and(|(open, close)| {
        let names = (open + 1..close).all(|i| {
            if (i - open) % 2 == 1 { is_name(tokens.at(i)) } else { tokens.at(i) == "," }
        });
        names && tokens.at(close + 1) != ":"
    })
}

/// For each token, whether it stands where a type can be declared: in the file or in the block of
/// a namespace or of a type, not among the statements of a member.
pub(super) fn declaring_places(tokens: &Tokens) -> Vec<bool> {
    let mut blocks = Vec::new();
    (0..tokens.count())
        .map(|at| {
            let declaring = blocks.last() != Some(&false);
            match tokens.at(at) {
                "{" => blocks.push(opens_declarations(tokens, at)),
                "}" => {
                    blocks.pop();
                }
                _ => {}
            }
            declaring
        })
        .collect()
}

/// Whether the header before the `{` at token `open` declares a namespace or a type.
fn opens_declarations(tokens: &Tokens, open: usize) -> bool {
    (0..open)
        .rev()
        .take_while(|&at| !matches!(tokens.at(at), ";" | "{" | "}"))
        .any(|at| DECLARING.contains(&tokens.at(at)) && is_name(tokens.at(at + 1)))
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
        open = closing(tokens, open)? + 1;
    }
    if tokens.at(open) != "(" {
        return None;
    }
    let close = closing(tokens, open)?;
    let ends = matches!(tokens.at(close + 1), ";" | "{" | ":" | "where");
    let list: Vec<&str> = (open + 1..close).map(|i| tokens.at(i)).collect();
    (ends && types_alone(&list)).then_some((open, close))
}

/// Whether each element of a list is one type: outside brackets a name starts the element or
/// follows the `.` or `::` of a qualified name, so no element is a type and a name.
fn types_alone(list: &[&str]) -> bool {
    let (mut depth, mut previous) = (0, ",");
    for &word in list {
        let fits = match word {
            "," | "." | "::" | "?" | "*" | "<" | "[" => previous != ",",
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

/// The tuple type that ends at token `close`, before `[]` or `?[]` where a pattern or a type may
/// stand, written as the name `T`: its other tokens are blanked, so comments and line breaks stay.
pub(super) fn tuple_array_as_name(tokens: &Tokens, close: usize) -> Vec<Edit> {
    if tokens.at(close) != ")" || !opens_array(tokens, close + 1) {
        return Vec::new();
    }
    let Some(open) = tuple_open(tokens, close) else {
        return Vec::new();
    };
    let blank = |at: usize| over(tokens, at, " ".repeat(tokens.at(at).len()));
    std::iter::once(over(tokens, open, "T".to_owned())).chain((open + 1..=close).map(blank)).collect()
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
