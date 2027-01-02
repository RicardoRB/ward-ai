//! Repairs for valid TypeScript type syntax that tree-sitter-typescript 0.23 does not read. Each
//! overwrites single bytes, so every offset stays, and the builder reads the words from the
//! original text.

use super::modules::{is_word, strip_word};
use super::edits::{blank, write};
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;

/// The `type` of `export type *`, and the variance modifiers of a type parameter.
const TYPE_KEYWORD: &str = "type";
const IN_MODIFIER: &str = "in";
const OUT_MODIFIER: &str = "out";

/// The variance modifiers (`in`, `out`) of the type parameter whose first one is token `i`,
/// blanked: tree-sitter-typescript 0.23 has none. The word stands after `<`, `,` or another
/// modifier and before a name, as in `interface Box<in out T>`; the builder reads the words from
/// the original text (see `type_parameter`).
pub(super) fn variance_modifiers(view: &View, i: usize) -> Vec<Edit> {
    if i > 0 && is_variance_modifier(view, i - 1) {
        return Vec::new();
    }
    (i..view.code.tokens.len())
        .take_while(|&at| is_variance_modifier(view, at))
        .map(|at| blank(&view.text, view.range(at)))
        .collect()
}

fn is_variance_modifier(view: &View, at: usize) -> bool {
    let word = view.code.text(at);
    if word != IN_MODIFIER && word != OUT_MODIFIER {
        return false;
    }
    let after = &view.text[view.end(at)..];
    let spaced = after.starts_with(|c: char| c.is_ascii_whitespace());
    let named = after.trim_start().starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$');
    let head = code_before(view.head(view.range(at).start));
    let opens = match head.as_bytes().last() {
        Some(b'<' | b',') => true,
        Some(c) => c.is_ascii_alphabetic() && is_variance_word(head),
        None => false,
    };
    spaced && named && opens
}

/// `head` without the blanks and block comments at its end.
fn code_before(head: &str) -> &str {
    let mut head = head.trim_end();
    while let Some(open) = head.strip_suffix("*/").and_then(|body| body.rfind("/*")) {
        head = head[..open].trim_end();
    }
    head
}

/// Whether `head` ends with modifiers of a type parameter (`const`, `in`, `out`) that follow `<` or
/// `,`.
fn is_variance_word(head: &str) -> bool {
    let mut head = head;
    while let Some(rest) = ["const", IN_MODIFIER, OUT_MODIFIER].iter().find_map(|word| strip_word(head, word)) {
        head = code_before(rest);
    }
    head.ends_with(['<', ','])
}

/// The `type` of `export type *` at token `i`, blanked: tree-sitter-typescript 0.23 does not parse
/// it, while the ANTLR grammar reads a `typeOnlyModifier`.
pub(super) fn export_type_star(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, TYPE_KEYWORD) else {
        return Vec::new();
    };
    let exported = view.code.before(i, 1) == "export" && view.code.text(i + 1).starts_with('*');
    if exported && view.head(at).ends_with(|c: char| c.is_whitespace()) { vec![blank(&view.text, view.range(i))] } else { Vec::new() }
}

/// The `type` of `import type a = b.c` at token `i`, blanked.
pub(super) fn import_type_alias(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, TYPE_KEYWORD) else {
        return Vec::new();
    };
    let after = view.rest(at + TYPE_KEYWORD.len());
    let alias = after.trim_start().trim_start_matches(is_word).trim_start();
    let named = !after.trim_start().starts_with('=');
    let value = alias.strip_prefix('=').map(str::trim_start);
    let imported = strip_word(view.head(at).trim_end(), "import").is_some();
    if imported && named && value.is_some_and(|name| !name.starts_with("require")) { vec![blank(&view.text, view.range(i))] } else { Vec::new() }
}

/// The `abstract` of `export default abstract class {` at token `i`, blanked.
pub(super) fn unnamed_abstract_class(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, "abstract") else {
        return Vec::new();
    };
    let after = view.rest(view.end(i)).trim_start().strip_prefix("class").map(str::trim_start);
    let unnamed = after.is_some_and(|rest| rest.starts_with('{') || rest.starts_with("extends ") || rest.starts_with("implements "));
    let exported = strip_word(view.head(at).trim_end(), "default").is_some();
    if unnamed && exported { vec![blank(&view.text, view.range(i))] } else { Vec::new() }
}

/// The `<` or `<<` of `a as bigint < b` at token `i`, the `bigint`, written as `>`.
pub(super) fn bigint_comparison(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, "bigint") else {
        return Vec::new();
    };
    let head = view.head(at).trim_end();
    let asserted = ["as", "satisfies"].iter().any(|operator| strip_word(head, operator).is_some());
    let rest = view.rest(view.end(i)).trim_start();
    if !asserted || !rest.starts_with('<') {
        return Vec::new();
    }
    let sign = view.text.len() - rest.len();
    let length = rest.len() - rest.trim_start_matches('<').len();
    vec![write(sign, &">".repeat(length))]
}

/// The `static` of a static index signature at token `i`, as in `static [key: string]: T`, blanked.
pub(super) fn static_index(view: &View, i: usize) -> Vec<Edit> {
    if view.is(i, "static").is_none() {
        return Vec::new();
    }
    let rest = view.rest(view.end(i)).trim_start();
    let rest = rest.strip_prefix("readonly").map_or(rest, str::trim_start);
    let index = rest.strip_prefix('[').map(|key| key.trim_start().trim_start_matches(is_word).trim_start());
    if index.is_some_and(|key| key.starts_with(':')) { vec![blank(&view.text, view.range(i))] } else { Vec::new() }
}

/// What tree-sitter reads in place of the `import` of `typeof import(`: a name of the same length.
const IMPORT_AS_NAME: &str = "_mport";

/// The `import` of the `typeof import(` at token `i` written as a name: as a type argument of a
/// call (`f<typeof import("m")>()`) tree-sitter-typescript 0.23 reads `<` as a comparison and
/// fails, while it reads `typeof name("m")` as a type query. The builder reads `import` from the
/// original text (see `import_type_parts`), so the tree is the ANTLR `importType`.
pub(super) fn type_query_import(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, "import") else {
        return Vec::new();
    };
    let spaced = view.head(at).ends_with(|c: char| c.is_whitespace());
    let typeof_before = view.code.before(i, 1) == "typeof" && spaced;
    if typeof_before && view.code.text(i + 1) == "(" { vec![write(at, IMPORT_AS_NAME)] } else { Vec::new() }
}

/// The `import("m")` at token `i` that a dotted name and `<`, `[`, `)`, `|` or `&` follow, or that
/// `[]` or `["name"]` follows, written as `_` bytes: tree-sitter-typescript 0.23 reads
/// `import("m").Shape` as a type but fails on the type arguments or the array suffix after it, while
/// it reads `_______.Shape<string>` as a generic type and `_______.Shape[]` as an array type. The
/// builder reads `import`, the parentheses and the string from the original text (see
/// `masked_import_type`).
pub(super) fn generic_import_type(view: &View, i: usize) -> Vec<Edit> {
    let Some(at) = view.is(i, "import") else {
        return Vec::new();
    };
    let text = &view.text;
    let word_before = view.head(at).chars().last().is_none_or(|c| !(is_word(c) || c == '.'));
    match word_before.then(|| import_call_end(text, at)).flatten() {
        Some(end) if generic_name_follows(&text[end..]) => vec![write(at, &"_".repeat(end - at))],
        _ => Vec::new(),
    }
}

/// The end of `import ( "m" )` at `at`: a string with no escape or line break, spaces allowed.
fn import_call_end(text: &str, at: usize) -> Option<usize> {
    let after_word = &text[at + "import".len()..];
    let open = after_word.trim_start_matches(' ').strip_prefix('(')?;
    let string = open.trim_start_matches(' ');
    let quote = string.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let body = &string[1..];
    let close = body.find([quote, '\\', '\n'])?;
    let rest = body[close..].strip_prefix(quote)?.trim_start_matches(' ').strip_prefix(')')?;
    Some(text.len() - rest.len())
}

/// Whether `rest` continues the type of an `import("m")`: one or more `.name` and then `<`, `[`,
/// `)`, `|` or `&`, or, after the call, a member `["name"]` or the array suffix `[]`. A property of the promise of
/// a runtime `import()` is only read to call it, as in `.then(`.
fn generic_name_follows(rest: &str) -> bool {
    let mut rest = rest;
    let mut names = 0;
    while let Some(after_dot) = rest.strip_prefix('.') {
        let name = after_dot.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(after_dot.len());
        if name == 0 {
            return false;
        }
        names += 1;
        rest = &after_dot[name..];
    }
    let rest = rest.trim_start();
    if names == 0 {
        let member = rest.strip_prefix('[').is_some_and(|key| key.trim_start().starts_with(['"', '\'']));
        return member || is_array_suffix(rest.strip_prefix(')').map_or(rest, str::trim_start));
    }
    rest.starts_with(['<', '[', ')']) || starts_type_operator(rest)
}

fn is_array_suffix(rest: &str) -> bool {
    rest.strip_prefix('[').is_some_and(|inside| inside.trim_start().starts_with(']'))
}

/// Whether `rest` starts with the `|` or `&` of a union or intersection type.
fn starts_type_operator(rest: &str) -> bool {
    ['|', '&'].iter().any(|&sign| rest.strip_prefix(sign).is_some_and(|tail| !tail.starts_with(sign)))
}
