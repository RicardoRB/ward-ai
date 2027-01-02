//! Repairs for keywords that are names where they stand (`yield` outside a generator, `let` before
//! a line break and a keyword) and for assignment targets that tree-sitter-javascript does not read.
//! Each one overwrites single characters by ASCII ones, so every offset stays, and the builder
//! reads the words and signs from the original text.

use super::code::Code;
use super::functions::Functions;
use super::edits::write;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;
use crate::infrastructure::typescript::flow::kind::Kind;

/// The place of the `=` after the `(` of `for (var a = b`.
const VARIABLE_VALUE: usize = 3;

pub(super) const RESERVED: [&str; 36] = [
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export",
    "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super",
    "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
];

/// The last character of the word at token `at` written as `_`, so it is a name.
fn as_a_name(view: &View, at: usize) -> Edit {
    let word = view.code.text(at).trim_end_matches('*').len();
    write(view.range(at).start + word - 1, "_")
}

/// The token `at` as a name when `is_name` says that it is one here.
fn name_edit(view: &View, at: usize, is_name: impl Fn(&Code, usize) -> bool) -> Vec<Edit> {
    if is_name(&view.code, at) { vec![as_a_name(view, at)] } else { Vec::new() }
}

/// `yield` outside of a generator, with every other such name of its top-level statement:
/// tree-sitter reads the others as an operator without an error, so they only change together.
pub(super) fn yield_name(view: &View, at: usize) -> Vec<Edit> {
    if !is_yield_name(&view.code, at) {
        return Vec::new();
    }
    statement_around(&view.code, at)
        .filter(|&other| is_yield_name(&view.code, other))
        .map(|other| as_a_name(view, other))
        .collect()
}

fn is_yield_name(code: &Code, at: usize) -> bool {
    matches!(code.text(at), "yield" | "yield*") && !Functions(code).body_around(at).is_some_and(|body| body.generator)
}

/// The tokens of the statement outside of every bracket that holds token `at`.
fn statement_around(code: &Code, at: usize) -> std::ops::Range<usize> {
    let outer = std::iter::successors(Some(at), |&inner| code.tokens[inner].around).last().unwrap_or(at);
    let ends = |i: &usize| code.tokens[*i].around.is_none() && matches!(code.text(*i), ";" | "}");
    let from = (0..outer).rev().find(ends).map_or(0, |end| end + 1);
    let to = (at..code.tokens.len()).find(ends).map_or(code.tokens.len(), |end| end + 1);
    from..to
}

/// `undefined` that is assigned or updated.
pub(super) fn updated_undefined(view: &View, at: usize) -> Vec<Edit> {
    name_edit(view, at, |code, at| code.text(at) == "undefined" && is_updated(code, at))
}

/// `using` before `of`, which declares nothing.
pub(super) fn using_before_of(view: &View, at: usize) -> Vec<Edit> {
    name_edit(view, at, |code, at| {
        code.text(at) == "using" && code.text(at + 1) == "of" && !matches!(code.text(at + 2), "=" | ";" | ",")
    })
}

/// `of` as the name before `of`, or as the parameter of `async of => a`.
pub(super) fn of_name(view: &View, at: usize) -> Vec<Edit> {
    name_edit(view, at, |code, at| {
        code.text(at) == "of" && (code.before(at, 1) == "of" || code.before(at, 1) == "async" && code.text(at + 1) == "=>")
    })
}

/// A reserved word that names a namespace export: `export * as function`.
pub(super) fn star_alias(view: &View, at: usize) -> Vec<Edit> {
    name_edit(view, at, |code, at| {
        RESERVED.contains(&code.text(at)) && code.before(at, 1) == "as" && code.before(at, 2) == "*"
    })
}

/// Whether `++`, `--` or an assignment changes the name at `at`.
fn is_updated(code: &Code, at: usize) -> bool {
    let update = |text: &str| matches!(text, "++" | "--");
    update(code.before(at, 1)) || update(code.text(at + 1)) && !code.on_new_line(at + 1) || is_assignment(code.text(at + 1))
}

fn is_assignment(text: &str) -> bool {
    text.ends_with('=') && !matches!(text, "==" | "===" | "!=" | "!==" | "<=" | ">=")
}

/// The parentheses around each target of the destructuring assignment that the bracket at token
/// `open` starts, blanked: all of them, as one that stays keeps the pattern unread.
pub(super) fn wrapped_targets(view: &View, open: usize) -> Vec<Edit> {
    let code = &view.code;
    let outermost = matches!(code.text(open), "[" | "{")
        && is_pattern(code, open)
        && !code.tokens[open].around.is_some_and(|around| is_pattern(code, around));
    let Some(close) = code.tokens[open].pair.filter(|_| outermost) else {
        return Vec::new();
    };
    (open + 1..close)
        .filter(|&at| code.text(at) == "(" && is_wrapped_target(code, at))
        .flat_map(|at| [Some(at), code.tokens[at].pair])
        .flatten()
        .map(|at| write(view.range(at).start, " "))
        .collect()
}

/// The `=` or compound assignment after a call, which sloppy code may assign to.
pub(super) fn call_assignment(view: &View, at: usize) -> Vec<Edit> {
    let sign = match view.code.text(at) {
        "=" => "<",
        "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" => "=",
        _ => return Vec::new(),
    };
    if !assigns_to_call(&view.code, at) {
        return Vec::new();
    }
    vec![write(view.range(at).start, sign)]
}

/// The `in` of `for (var a = b in c)`, written `of`.
pub(super) fn initialized_for_in(view: &View, at: usize) -> Vec<Edit> {
    if view.code.text(at) == "in" && follows_initializer(&view.code, at) {
        return vec![write(view.range(at).start, "of")];
    }
    Vec::new()
}

/// A regular expression that starts with `=`.
pub(super) fn regex_equals(view: &View, at: usize) -> Vec<Edit> {
    let token = &view.code.tokens[at];
    if token.kind == Kind::RegularExpressionLiteral && view.lexed[token.start + 1] == '=' {
        return vec![write(view.range(at).start + 1, "_")];
    }
    Vec::new()
}

/// A member of an octal number: `017.toString()`.
pub(super) fn octal_member(view: &View, at: usize) -> Vec<Edit> {
    if !is_octal(view.code.text(at)) || view.code.text(at + 1) != "." {
        return Vec::new();
    }
    let range = view.range(at);
    vec![write(range.start, "1"), write(range.end - 1, "n")]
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
