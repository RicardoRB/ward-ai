//! Repairs for valid TypeScript and JavaScript that tree-sitter rejects because it reads a name as
//! a keyword. Each writes the last byte of the word as `_`, so every offset stays, and the builder
//! reads the words from the original text.

use super::edits::write;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;

/// Whether the text before and after a word puts it in a place where it is a name.
type IsName = fn(&str, &str) -> bool;

/// The word of token `i` written as a name, when it is one of `words` and `is_name` says that the
/// code around it makes it a name.
fn name(view: &View, i: usize, words: &[&str], is_name: IsName) -> Vec<Edit> {
    let word = view.code.text(i).trim_end_matches('*');
    if !words.contains(&word) {
        return Vec::new();
    }
    let at = view.range(i).start;
    let (before, after) = (view.head(at), view.rest(at + word.len()));
    let whole = !before.ends_with(is_word) && !after.starts_with(is_word);
    if whole && is_name(before, after) { vec![write(at + word.len() - 1, "_")] } else { Vec::new() }
}

/// The keywords that can label a tuple element or name a variable that is compared.
const TYPE_WORDS: [&str; 21] = [
    "abstract", "any", "await", "boolean", "delete", "infer", "keyof", "never", "new", "number", "object", "readonly",
    "string", "symbol", "type", "typeof", "undefined", "unique", "unknown", "void", "yield",
];

/// The reserved words that an import or export list can name.
const LISTED: [&str; 35] = [
    "break", "case", "catch", "class", "const", "continue", "debugger", "delete", "do", "else", "enum", "export",
    "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return",
    "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
];

pub(super) fn tuple_label_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &TYPE_WORDS, tuple_label)
}

pub(super) fn compared_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["abstract", "infer", "keyof", "never", "readonly", "unique", "unknown"], compared)
}

pub(super) fn member_keyword_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["abstract", "accessor"], member_name)
}

pub(super) fn member_operator_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["in", "instanceof"], member_on_new_line)
}

pub(super) fn using_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["using"], not_a_using_declaration)
}

pub(super) fn listed_type_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["type"], listed_name)
}

pub(super) fn operator_as_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["as", "satisfies"], as_name)
}

pub(super) fn type_only_as_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["as"], type_only_as)
}

pub(super) fn type_only_from_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["from"], type_only_from)
}

pub(super) fn abstract_statement_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &["abstract"], statement_name)
}

pub(super) fn listed_keyword_name(view: &View, i: usize) -> Vec<Edit> {
    name(view, i, &LISTED, listed_keyword)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The label of a tuple element: `[string: T]`, `[a: T, never?: U]`, `[...any: T[]]`.
fn tuple_label(before: &str, after: &str) -> bool {
    let head = before.trim_end();
    let head = head.strip_suffix("...").unwrap_or(head).trim_end();
    let rest = after.trim_start();
    head.ends_with(['[', ',']) && (rest.starts_with(':') || rest.starts_with("?:"))
}

/// A variable after `<` or `<=` that no type syntax follows, as in `n < never.length`: a type
/// argument is followed by `>`, `,`, `[]`, `|`, `&` or the operand of its keyword.
fn compared(before: &str, after: &str) -> bool {
    let head = before.trim_end();
    let less = head.ends_with('<') || head.ends_with("<=");
    let rest = after.trim_start();
    let operand = rest.starts_with(is_word) || rest.starts_with(['{', '\'', '"']);
    less && !operand && !continues_type(rest) && !type_bracket(after)
}

/// Whether `rest` goes on as a type does after a type name.
fn continues_type(rest: &str) -> bool {
    let single = |sign: char, double: &str| rest.starts_with(sign) && !rest.starts_with(double);
    rest.starts_with(['>', ',']) || rest.starts_with("[]") || single('|', "||") || single('&', "&&")
}

/// Whether the bracket that follows a word belongs to a type, as in `keyof (A)`, `keyof(A)>` or
/// `readonly[A, B]>`. A call or an index has no space before its bracket, and what follows the
/// bracket is no type syntax.
fn type_bracket(after: &str) -> bool {
    let rest = after.trim_start();
    let close = match rest.chars().next() {
        Some('(') => ')',
        Some('[') => ']',
        _ => return false,
    };
    let open = if close == ')' { '(' } else { '[' };
    let spaced = rest.len() != after.len();
    spaced || after_closing(rest, open, close).is_some_and(|tail| {
        let tail = tail.trim_start();
        continues_type(tail) || tail.starts_with('[') || tail.starts_with("extends")
    })
}

/// The name of a property or method: `abstract: T`, `abstract?: T`, `abstract(): void`.
fn member_name(_: &str, after: &str) -> bool {
    after.starts_with(['(', '<']) || ["?(", "?<"].iter().any(|s| after.starts_with(s)) || typed(after)
}

/// Whether `: T` or `?: T` follows.
fn typed(after: &str) -> bool {
    let rest = after.trim_start();
    rest.starts_with(':') || rest.starts_with("?:")
}

/// A member that starts its line: after a member with no `;`, tree-sitter reads the word as the
/// operator of the type before it. An operator has a space before its `(`.
fn member_on_new_line(before: &str, after: &str) -> bool {
    before.trim_end_matches([' ', '\t']).ends_with('\n') && member_name(before, after)
}

/// `type` as a name in an import or export list: `{ type }`, `{ a, type as x }`. In `{ type T }`,
/// `{ type as }` and `{ type as as x }` it is the modifier of a type-only name.
fn listed_name(before: &str, after: &str) -> bool {
    let alias = |rest: &str| {
        let tail = rest.strip_prefix("as")?;
        (!tail.starts_with(is_word)).then(|| tail.trim_start().to_owned())
    };
    let rest = after.trim_start();
    let renamed = alias(rest).is_some_and(|name| match alias(&name) {
        Some(last) => ends(&last),
        None => name.starts_with(is_word) || name.starts_with(['"', '\'']),
    });
    before.trim_end().ends_with(['{', ',']) && (ends(rest) || renamed)
}

/// Whether a name of an import or export list ends before `rest`.
fn ends(rest: &str) -> bool {
    rest.starts_with([',', '}'])
}

/// A reserved word in an import or export list: `{ class as x }`, `{ x as do }`, `{ if }`.
fn listed_keyword(before: &str, after: &str) -> bool {
    let head = before.trim_end();
    let rest = after.trim_start();
    let renamed = rest.strip_prefix("as").is_some_and(|tail| !tail.starts_with(is_word));
    let first = head.ends_with(['{', ',']) && (renamed || ends(rest));
    let alias = strip_word(head, "as").is_some() && ends(rest);
    (first || alias) && in_module_list(before)
}

/// Whether `before` ends inside the braces of an `import` or `export`.
fn in_module_list(before: &str) -> bool {
    let Some(open) = before.rfind('{') else {
        return false;
    };
    let listed = before[open + 1..].chars().all(|c| is_word(c) || c.is_whitespace() || matches!(c, ',' | '"' | '\''));
    let head = before[..open].trim_end();
    let head = strip_word(head, "type").unwrap_or(head).trim_end();
    let after_default = || {
        let default = head.strip_suffix(',')?.trim_end().trim_end_matches(is_word);
        strip_word(default.trim_end(), "import")
    };
    listed && (strip_word(head, "export").is_some() || strip_word(head, "import").is_some() || after_default().is_some())
}

/// `head` without the whole word `word` at its end.
fn strip_word<'a>(head: &'a str, word: &str) -> Option<&'a str> {
    head.strip_suffix(word).filter(|rest| !rest.ends_with(is_word))
}

/// An `as` or `satisfies` where a name starts, as in `let as`, `f(as)` and `async as => as`: the operator follows
/// a value, a name or the `const` of `as const`.
fn as_name(before: &str, after: &str) -> bool {
    let head = before.trim_end();
    if strip_word(head, "const").is_some_and(|value| strip_word(value.trim_end(), "as").is_some()) {
        return false;
    }
    let opened = head.is_empty() || head.ends_with("=>") || head.ends_with(['(', '[', '{', ',', ';', '=', ':', '&', '|']);
    let parameter = strip_word(head, "async").is_some() && after.trim_start().starts_with("=>");
    opened || parameter || ["let", "const", "var", "return"].iter().any(|word| strip_word(head, word).is_some())
}

/// `as` as a type-only name in an import or export list: `{ type as }`, `{ type as as x }`.
fn type_only_as(before: &str, after: &str) -> bool {
    let list = strip_word(before.trim_end(), "type").map(str::trim_end);
    let rest = after.trim_start();
    let renamed = rest.strip_prefix("as").filter(|tail| !tail.starts_with(is_word)).is_some_and(|tail| !ends(tail.trim_start()));
    list.is_some_and(|head| head.ends_with(['{', ','])) && (ends(rest) || renamed)
}

/// `from` as the name of a type-only default import: `import type from from "m"`.
fn type_only_from(before: &str, after: &str) -> bool {
    let import = strip_word(before.trim_end(), "type").and_then(|head| strip_word(head.trim_end(), "import"));
    let rest = after.trim_start().strip_prefix("from");
    import.is_some() && rest.is_some_and(|tail| tail.trim_start().starts_with(['"', '\'']))
}

/// A variable that starts a statement and is all of it or is assigned: `abstract;`, `abstract = a`.
fn statement_name(before: &str, after: &str) -> bool {
    let head = before.trim_end();
    let starts = head.is_empty() || head.ends_with([';', '{', '}']) || before[head.len()..].contains('\n');
    let rest = after.trim_start();
    starts && (rest.starts_with(';') || rest.starts_with('=') && !rest.starts_with("=="))
}

/// A `using` that no name follows on its line: a `using` declaration is `using` and a name.
fn not_a_using_declaration(_: &str, after: &str) -> bool {
    let rest = after.trim_start_matches([' ', '\t']);
    let operator = ["in", "instanceof", "as", "satisfies"]
        .iter()
        .any(|w| rest.strip_prefix(w).is_some_and(|tail| !tail.starts_with(is_word)));
    operator || !rest.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$')
}

/// What follows the `close` that matches the `open` at the start of `code`. The `>` of an arrow
/// closes nothing.
pub(super) fn after_closing(code: &str, open: char, close: char) -> Option<&str> {
    let mut depth = 0_usize;
    let mut last = ' ';
    for (at, c) in code.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close && !(c == '>' && last == '=') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(&code[at + 1..]);
            }
        }
        last = c;
    }
    None
}
