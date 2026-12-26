//! Repairs for valid TypeScript that tree-sitter-typescript 0.23 rejects: keywords used as names
//! and generic call signatures that follow a member with no separator. Each repair changes single
//! bytes, so every offset stays, and the builder reads the words from the original text.

use tree_sitter::{Language, Node, Parser};

/// Whether the text before and after a word puts it in a place where it is a name.
type IsName = fn(&str, &str) -> bool;

/// The words that tree-sitter reads as keywords although they are names, with the place of each.
const NAMES: &[(&[&str], IsName)] = &[
    (
        &[
            "abstract", "any", "await", "boolean", "delete", "infer", "keyof", "never", "new", "number", "object",
            "readonly", "string", "symbol", "type", "typeof", "undefined", "unique", "unknown", "void", "yield",
        ],
        tuple_label,
    ),
    (&["abstract", "infer", "keyof", "never", "readonly", "unique", "unknown"], compared),
    (&["abstract", "accessor"], member_name),
    (&["in", "instanceof"], member_on_new_line),
    (&["using"], not_a_using_declaration),
    (&["type"], listed_name),
    (&["as", "satisfies"], as_name),
    (&["as"], type_only_as),
    (&["from"], type_only_from),
    (&["abstract"], statement_name),
    (
        &[
            "break", "case", "catch", "class", "const", "continue", "debugger", "delete", "do", "else", "enum", "export",
            "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return",
            "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
        ],
        listed_keyword,
    ),
];

/// Returns `text` with the contents of its comments, strings, regexes and JSX text overwritten by
/// spaces, so a repair reads only code. Line breaks and every byte offset stay.
pub(super) fn code_view(text: &str, language: &Language) -> String {
    let mut parser = Parser::new();
    let tree = parser.set_language(language).ok().and_then(|()| parser.parse(text, None));
    let mut out = text.as_bytes().to_vec();
    if let Some(tree) = tree {
        blank(tree.root_node(), &mut out);
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

fn blank(node: Node, out: &mut [u8]) {
    if matches!(node.kind(), "comment" | "string_fragment" | "escape_sequence" | "regex_pattern" | "jsx_text") {
        for byte in &mut out[node.byte_range()] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        blank(child, out);
    }
}

/// Returns `text` with the last byte of each word of `NAMES` that is a name in `code`, its
/// `code_view`, overwritten by `_`.
pub(super) fn mask_names(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    for (words, is_name) in NAMES {
        for word in *words {
            for (at, _) in code.match_indices(word) {
                let (before, after) = (&code[..at], &code[at + word.len()..]);
                if !before.ends_with(is_word) && !after.starts_with(is_word) && is_name(before, after) {
                    out[at + word.len() - 1] = b'_';
                }
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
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

/// Returns `text` with the `static` of each static index signature, as in `static [key: string]: T`,
/// overwritten by spaces; the builder reads it from the original text. `code` is the `code_view` of
/// `text`.
pub(super) fn hide_static_index(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    for (at, word) in code.match_indices("static") {
        let after = &code[at + word.len()..];
        let rest = after.trim_start();
        let rest = rest.strip_prefix("readonly").map_or(rest, str::trim_start);
        let index = rest.strip_prefix('[').map(|key| key.trim_start().trim_start_matches(is_word).trim_start());
        if !code[..at].ends_with(is_word) && !after.starts_with(is_word) && index.is_some_and(|key| key.starts_with(':')) {
            out[at..at + word.len()].fill(b' ');
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// A `using` that no name follows on its line: a `using` declaration is `using` and a name.
fn not_a_using_declaration(_: &str, after: &str) -> bool {
    let rest = after.trim_start_matches([' ', '\t']);
    let operator = ["in", "instanceof", "as", "satisfies"]
        .iter()
        .any(|w| rest.strip_prefix(w).is_some_and(|tail| !tail.starts_with(is_word)));
    operator || !rest.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$')
}

/// Returns `text` with a `;` at the first indent byte of each line whose code is a generic call
/// signature that follows a member with no separator (`<T>(x: T): T` after `(): Foo` in an
/// interface): tree-sitter reads the `<` as the start of an operator, while TypeScript inserts the
/// `;`. The builder drops it (see `is_semicolon`). `code` is the `code_view` of `text`. After `=>`
/// the line is the body of an arrow, a generic arrow function.
pub(super) fn separate_generic_signature(text: &str, code: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let mut offset = 0;
    let mut previous = "";
    for line in code.split_inclusive('\n') {
        let body = line.trim();
        let indented = out.get(offset).is_some_and(|c| *c == b' ' || *c == b'\t');
        let separated = previous.ends_with("=>") || previous.ends_with(|c| "{;,(=&|?:+-*%!<[".contains(c));
        if indented && body.starts_with('<') && !previous.is_empty() && !separated && opens_signature(code[offset..].trim_start()) {
            out[offset] = b';';
        }
        if !body.is_empty() {
            previous = body;
        }
        offset += line.len();
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Whether `code` starts with `<…>(…)` and then a return type or the end of the member. A JSX
/// element is followed by other code.
fn opens_signature(code: &str) -> bool {
    let parameters = code.strip_prefix('<').and_then(|_| after_closing(code, '<', '>'));
    let Some(arguments) = parameters.map(str::trim_start).filter(|rest| rest.starts_with('(')) else {
        return false;
    };
    after_closing(arguments, '(', ')').is_some_and(|rest| {
        let rest = rest.trim_start_matches([' ', '\t', '\r']);
        rest.is_empty() || rest.starts_with([':', ';', ',', '}', '\n'])
    })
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
