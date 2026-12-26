//! Repairs for keywords that are names where they stand (`yield` outside a generator, `let` before
//! a line break and a keyword) and for assignment targets that tree-sitter-javascript does not read.
//! Each one overwrites single characters by ASCII ones, so every offset stays, and the builder
//! reads the words and signs from the original text.

use super::code::Code;
use super::functions::Functions;
use super::kind::Kind;

/// The place of the `=` after the `(` of `for (var a = b`.
const VARIABLE_VALUE: usize = 3;

pub(super) const RESERVED: [&str; 36] = [
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export",
    "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super",
    "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
];

/// Overwrites the last character of each keyword that is a name by `_`.
pub(super) fn mask_loose_names(code: &Code, out: &mut [char]) {
    for (at, token) in code.tokens.iter().enumerate() {
        let is_name = match token.text.as_str() {
            "yield" | "yield*" => !Functions(code).body_around(at).is_some_and(|body| body.generator),
            "await" => is_await_name(code, at),
            "let" => code.on_new_line(at + 1) && RESERVED.contains(&code.text(at + 1)) && !matches!(code.text(at + 1), "in" | "instanceof"),
            "undefined" => is_updated(code, at),
            "using" => code.text(at + 1) == "of" && !matches!(code.text(at + 2), "=" | ";" | ","),
            "of" => code.before(at, 1) == "of" || code.before(at, 1) == "async" && code.text(at + 1) == "=>",
            word => RESERVED.contains(&word) && code.before(at, 1) == "as" && code.before(at, 2) == "*",
        };
        if is_name {
            let word = token.text.trim_end_matches('*').len();
            out[token.start + word - 1] = '_';
        }
        if is_name && token.text == "let" {
            out[token.stop].is_ascii_whitespace().then(|| out[token.stop] = ';');
        }
    }
}

/// `await` in a function that is not `async`, or declared or used as a value at the top level.
fn is_await_name(code: &Code, at: usize) -> bool {
    match Functions(code).body_around(at) {
        Some(body) => !body.asynchronous,
        None => {
            matches!(code.text(at + 1), "," | ";" | "=" | ")" | "}" | "]" | ":" | ".") || matches!(code.before(at, 1), "var" | "function" | "class")
        }
    }
}

/// Whether `++`, `--` or an assignment changes the name at `at`.
fn is_updated(code: &Code, at: usize) -> bool {
    let update = |text: &str| matches!(text, "++" | "--");
    update(code.before(at, 1)) || update(code.text(at + 1)) && !code.on_new_line(at + 1) || is_assignment(code.text(at + 1))
}

fn is_assignment(text: &str) -> bool {
    text.ends_with('=') && !matches!(text, "==" | "===" | "!=" | "!==" | "<=" | ">=")
}

/// Hides the parentheses around each target of a destructuring assignment, and rewrites the signs
/// that tree-sitter-javascript reads differently: a call as an assignment target, the `in` of
/// `for (var a = b in c)`, a regular expression that starts with `=`, and a member of an octal number.
pub(super) fn mask_targets(code: &Code, out: &mut [char]) {
    for (at, token) in code.tokens.iter().enumerate() {
        match token.text.as_str() {
            "(" if is_wrapped_target(code, at) => {
                out[token.start] = ' ';
                token.pair.into_iter().for_each(|close| out[code.tokens[close].start] = ' ');
            }
            "=" if assigns_to_call(code, at) => out[token.start] = '<',
            "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" if assigns_to_call(code, at) => out[token.start] = '=',
            "in" if follows_initializer(code, at) => out[token.start..token.stop].copy_from_slice(&['o', 'f']),
            _ if token.kind == Kind::RegularExpressionLiteral && out[token.start + 1] == '=' => out[token.start + 1] = '_',
            _ if is_octal(&token.text) && code.text(at + 1) == "." => {
                out[token.start] = '1';
                out[token.stop - 1] = 'n';
            }
            _ => {}
        }
    }
}

fn is_octal(text: &str) -> bool {
    text.len() > 1 && text.starts_with('0') && text.bytes().all(|digit| digit.is_ascii_digit())
}

/// `(a)` or `((a.b))` as an element, a value or a rest of a destructuring pattern.
fn is_wrapped_target(code: &Code, open: usize) -> bool {
    let Some(close) = code.tokens[open].pair else {
        return false;
    };
    let mut outer = open;
    while code.before(outer, 1) == "(" && code.tokens[outer - 1].pair.is_some_and(|pair| pair == code.tokens[outer].pair.unwrap_or(0) + 1) {
        outer -= 1;
    }
    let after = code.tokens[outer].pair.map_or("", |end| code.text(end + 1));
    let element = matches!(code.before(outer, 1), "[" | "," | "..." | ":") && matches!(after, "]" | "}" | "," | "=");
    let first = code.is_word(open + 1) || code.text(open + 1) == "(";
    let simple = code.tokens[open + 1..close]
        .iter()
        .filter(|token| token.around == Some(open))
        .all(|token| token.text.starts_with(|c: char| c.is_alphanumeric() || "_$#.([)]`".contains(c)) && token.kind != Kind::Ellipsis);
    let in_brackets = code.tokens[outer].around.is_some_and(|around| code.text(around) != "(");
    element && first && simple && close > open + 1 && in_brackets && code.tokens[outer].around.is_some_and(|around| is_pattern(code, around))
}

/// Whether the brackets that open at `open` are, or stand inside, the left side of an assignment.
fn is_pattern(code: &Code, open: usize) -> bool {
    let Some(close) = code.tokens[open].pair.filter(|_| code.text(open) != "(") else {
        return false;
    };
    match code.text(close + 1) {
        "=" | "of" | "in" => true,
        "," | "]" | "}" => code.tokens[open].around.is_some_and(|around| is_pattern(code, around)),
        _ => false,
    }
}

/// The `=` of `f() = a`, valid in sloppy code, before a value without operators.
fn assigns_to_call(code: &Code, at: usize) -> bool {
    let call = code.sibling_before(at).filter(|open| code.text(*open) == "(").is_some_and(|open| {
        (code.is_word(open - open.min(1)) || matches!(code.before(open, 1), ")" | "]")) && !RESERVED.contains(&code.before(open, 1))
    });
    let value = code.tokens[at + 1..].iter().filter(|token| token.around == code.tokens[at].around).take_while(|token| token.text != ";" && !token.on_new_line);
    call && value.into_iter().all(|token| token.text.starts_with(|c: char| c.is_alphanumeric() || "_$.([)]'\"".contains(c)))
}

/// The last `in` of `for (var a = b in c)`.
fn follows_initializer(code: &Code, at: usize) -> bool {
    let Some(open) = code.tokens[at].around.filter(|open| code.before(*open, 1) == "for" && code.text(open + 1) == "var") else {
        return false;
    };
    let header = |from: usize| code.tokens[from..].iter().take_while(|token| token.start < code.tokens[open].pair.map_or(0, |close| code.tokens[close].start)).filter(|token| token.around == Some(open));
    code.text(open + VARIABLE_VALUE) == "=" && !header(open + 1).any(|token| token.text == ";") && !header(at + 1).any(|token| token.text == "in")
}
