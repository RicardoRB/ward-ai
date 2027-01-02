//! Repairs for line breaks that tree-sitter reads wrongly: a missing `;` before a line that starts
//! with an operator, a bracket or the type parameters of a signature, a method cut out of its
//! class, and blanks outside ASCII before a line break. Each overwrites blanks, so every offset
//! stays, and the builder reads the words and the comments from the original text.

use super::modules::{is_word, strip_word, words};
use super::names::after_closing;
use super::edits::{change, write};
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;

/// The characters that make tree-sitter join a line to the one before, whatever that one ends with.
const JOINED: [char; 8] = ['[', '(', '/', '`', '+', '-', '*', '<'];
const EXPORT: &str = "export";
const VERTICAL_TAB: u8 = 0x0b;

/// The blanks outside ASCII, such as a no-break space, that stand before a line break or a comment
/// between token `i` and the one before it (or after the last token), as vertical tabs of the same
/// length: tree-sitter ends no statement after them. No repair overwrites a vertical tab, so none
/// cuts such a blank in two.
pub(super) fn plain_blanks(view: &View, i: usize) -> Vec<Edit> {
    let before = view.end_before(i)..view.range(i).start;
    let after = (i + 1 == view.code.tokens.len()).then(|| view.end(i)..view.text.len());
    let mut edits = Vec::new();
    for gap in std::iter::once(before).chain(after) {
        if !view.text[gap.clone()].is_ascii() {
            // The character after the gap says whether a line break or a comment follows it.
            let next = view.text[gap.end..].chars().next().map_or(0, char::len_utf8);
            let plain = plain_line_ends(&view.text[gap.start..gap.end + next]);
            edits.extend(change(&view.text, gap.clone(), &plain.as_bytes()[..gap.len()]));
        }
    }
    edits
}

/// `text` with the blanks outside ASCII before a line break or a `/` as vertical tabs.
pub(super) fn plain_line_ends(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let blank = |c: char| (c.is_whitespace() || c == '\u{feff}') && !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    for (end, _) in text.match_indices(['\n', '\r', '/']) {
        let start = text[..end].trim_end_matches(blank).len();
        if !text[start..end].is_ascii() {
            out[start..end].fill(VERTICAL_TAB);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Whether token `i` is the first code of its line; the byte where that line starts.
fn first_of_line(view: &View, i: usize) -> Option<usize> {
    let at = view.range(i).start;
    let line = view.line_start(at);
    view.words[line..at].trim().is_empty().then_some(line)
}

/// A `;` where a declaration or an arrow function ends at a line break and tree-sitter would join
/// the line that token `i` starts to it. The builder drops the `;` (see `is_semicolon`).
pub(super) fn line_semicolon(view: &View, i: usize) -> Vec<Edit> {
    let at = view.range(i).start;
    if !view.rest(at).starts_with(JOINED) {
        return Vec::new();
    }
    let Some(line) = first_of_line(view, i) else {
        return Vec::new();
    };
    let head = view.head(line).trim_end();
    if !(is_complete(head) || is_field_before_method(head, view.rest(line).trim_start())) {
        return Vec::new();
    }
    let blank_at = |byte: usize| view.text.as_bytes().get(byte).is_some_and(u8::is_ascii_whitespace);
    // A comment may follow `head` at once; the `;` then goes into the indent.
    let after_head = blank_at(head.len()).then_some(head.len());
    let indent = (at > line && blank_at(line)).then_some(line);
    after_head.or(indent).map(|byte| write(byte, ";")).into_iter().collect()
}

/// A `;` at the first indent byte of the line that token `i` starts when it is a generic call
/// signature that follows a member with no separator (`<T>(x: T): T` after `(): Foo` in an
/// interface): tree-sitter reads the `<` as the start of an operator, while TypeScript inserts the
/// `;`. After `=>` the line is the body of an arrow, a generic arrow function.
pub(super) fn signature_semicolon(view: &View, i: usize) -> Vec<Edit> {
    let at = view.range(i).start;
    if !view.rest(at).starts_with('<') {
        return Vec::new();
    }
    let Some(line) = first_of_line(view, i) else {
        return Vec::new();
    };
    let head = view.head(line).trim_end();
    let previous = head.rsplit('\n').next().unwrap_or(head).trim();
    let separated = previous.ends_with("=>") || previous.ends_with(|c| "{;,(=&|?:+-*%!<[".contains(c));
    let indented = view.text.as_bytes().get(line).is_some_and(|c| *c == b' ' || *c == b'\t');
    if !indented || previous.is_empty() || separated || !opens_signature(view.rest(at)) {
        return Vec::new();
    }
    vec![write(line, ";")]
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

/// The space before the `{` at token `i` that ends a line which is only `name (args) {` turned into
/// a `;`: the ANTLR grammar reads such a line, a method cut out of its class in a code fragment, as
/// a call statement with an empty `eos` followed by a block, which tree-sitter rejects. The builder
/// ignores the `;` (see `is_semicolon`) and `collect` drops its leaf.
pub(super) fn call_before_block(view: &View, i: usize) -> Vec<Edit> {
    if view.code.text(i) != "{" {
        return Vec::new();
    }
    let at = view.range(i).start;
    let line = view.line_start(at);
    let end = view.text[at..].find('\n').map_or(view.text.len(), |newline| at + newline);
    if !view.text[at + 1..end].trim().is_empty() {
        return Vec::new();
    }
    call_then_block(view.text[line..end].trim_end()).map(|space| write(line + space, ";")).into_iter().collect()
}

/// The offset of the space before the final `{` of `line` when it is `name (args) {`.
fn call_then_block(line: &str) -> Option<usize> {
    let head = line.strip_suffix('{')?;
    let call = head.trim_end();
    if !head.ends_with([' ', '\t']) || !call.ends_with(')') {
        return None;
    }
    let open = call.find('(')?;
    let name = call[..open].trim();
    let arguments = &call[open + 1..call.len() - 1];
    let named = name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    let statement = ["if", "for", "while", "switch", "catch", "with"].contains(&name);
    (named && !statement && !arguments.contains(['(', ')'])).then_some(head.len() - 1)
}

/// Whether `head` ends with code that no operator, call or index can continue.
fn is_complete(head: &str) -> bool {
    ends_module_declaration(head) || ends_with_unset_variable(head) || ends_with_arrow_block(head) || ends_with_type(head)
}

/// `a as T`, `a satisfies T` or `declare const a: T`: the last line ends with a type.
fn ends_with_type(head: &str) -> bool {
    let line = head.rsplit('\n').next().unwrap_or(head).trim_start();
    let name = line.trim_end_matches(is_word);
    let asserted = name.len() < line.len() && ["as", "satisfies"].iter().any(|word| strip_word(name.trim_end(), word).is_some_and(|value| !value.trim().is_empty()));
    let ambient = line.strip_prefix(EXPORT).unwrap_or(line).trim_start().strip_prefix("declare ").is_some_and(|variable| {
        let word = variable.split(|c: char| !is_word(c)).next().unwrap_or("");
        ["const", "let", "var"].contains(&word) && variable.contains(':') && !variable.contains('=')
    });
    asserted || ambient
}

/// `export {…}`, `import "m"` or `… from "m"`.
fn ends_module_declaration(head: &str) -> bool {
    if let Some(list) = head.strip_suffix('}') {
        let before = list.rfind('{').map_or("", |open| list[..open].trim_end());
        return strip_word(before, EXPORT).is_some();
    }
    let Some(quote) = head.chars().next_back().filter(|c| matches!(c, '"' | '\'')) else {
        return false;
    };
    let string = &head[..head.len() - 1];
    let before = string.rfind(quote).map_or("", |open| string[..open].trim_end());
    ["from", "import"].iter().any(|word| strip_word(before, word).is_some())
}

/// `let a`, or `var a = 1, b`: the last variable of the declaration has no value.
fn ends_with_unset_variable(head: &str) -> bool {
    let before = head.trim_end_matches(is_word);
    before.len() < head.len()
        && ["let", "var"].iter().any(|word| {
            words(before, word).last().is_some_and(|(at, _)| ends_a_list(&before[at + word.len()..]))
        })
}

/// Whether `variables`, the text between a `let` or `var` and a last name, is empty or a list that
/// goes on with that name: its brackets are closed, and its lines break after a comma.
fn ends_a_list(variables: &str) -> bool {
    let list = variables.trim();
    let count = |brackets: [char; 3]| list.matches(brackets).count();
    let closed = count(['(', '[', '{']) == count([')', ']', '}']);
    let one_statement = !list.contains(';') && list.lines().all(|line| line.trim().is_empty() || line.trim_end().ends_with(','));
    list.is_empty() || closed && one_statement
}

/// The block body of an arrow function: `=> {…}`.
fn ends_with_arrow_block(head: &str) -> bool {
    if !head.ends_with('}') {
        return false;
    }
    let mut depth = 0;
    let open = head.char_indices().rev().find(|(_, c)| {
        depth += i32::from(*c == '}') - i32::from(*c == '{');
        depth == 0
    });
    open.is_some_and(|(at, _)| head[..at].trim_end().ends_with("=>"))
}

/// Whether `head` ends with the name of a class field and `rest` starts with a method whose name is
/// computed, or with a generator method: no expression has a `{` right after its call.
fn is_field_before_method(head: &str, rest: &str) -> bool {
    let modifier = ["static", "get", "set"].iter().any(|word| strip_word(head, word).is_some());
    let name = rest.trim_start_matches('*').trim_start();
    let named = if name.starts_with('[') { after_closing(name, '[', ']') } else { Some(name.trim_start_matches(is_word)) };
    let parameters = named.map(str::trim_start).filter(|rest| rest.starts_with('('));
    let body = parameters.and_then(|list| after_closing(list, '(', ')')).is_some_and(|after| after.trim_start().starts_with('{'));
    head.ends_with(is_word) && !modifier && body
}
