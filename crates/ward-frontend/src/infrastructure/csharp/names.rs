//! Contextual keywords and `_` used as plain names.
//!
//! tree-sitter-c-sharp 0.24 lexes some contextual keywords as keywords wherever it can: a
//! statement that starts with `partial`, `required` or `record` is read as the start of a
//! declaration with that modifier, and `with`, `and` and `or` after a type are read as the
//! operator of the next pattern or expression. The C# grammar (ECMA-334, grammars-v4
//! `csharp/v8-spec`) gives these words no meaning outside those positions, so they are ordinary
//! identifiers elsewhere. `await` outside async code is a name too, which tree-sitter does not
//! read where an operand could start.
//!
//! Each group of words is a repair of the shared loop that writes such a name with a capital
//! first letter, which is an identifier for tree-sitter and has the same length, so every byte
//! offset stays; the shaped tree takes its token text from the original source, which keeps the
//! keyword as written. A name is changed only near the first error and only where the next token
//! cannot follow the keyword in its keyword use.

use super::lexer::Tokens;
use ward_frontend_core::infrastructure::repair::Edit;

/// Words that start a statement as a name: the next token is an operator, a member access, a call
/// or an index, none of which can follow the modifier or the record keyword.
pub(super) const STATEMENT_NAMES: [&str; 3] = ["partial", "required", "record"];

/// What follows `await` when it is a name: a token no operand of an `await` expression starts with.
const AFTER_AWAIT_NAME: &[u8] = b"=.),;:}?+-*/%<>&|^]";

/// Words that are the name of a declaration or pattern variable: the next token ends it.
pub(super) const DECLARED_NAMES: [&str; 3] = ["with", "and", "or"];

/// The edit that writes token `at` with a capital first letter, when it is one of the listed
/// keywords written as a name.
pub(super) fn name_use(tokens: &Tokens, at: usize) -> Option<Edit> {
    let (start, end) = tokens.span(at);
    let bytes = tokens.text().as_bytes();
    if !is_name_use(bytes, start, end) {
        return None;
    }
    let capital = if bytes[start] == b'_' { 'Z' } else { char::from(bytes[start].to_ascii_uppercase()) };
    Some(Edit { range: start..start + 1, replacement: capital.to_string() })
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

fn word_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() && is_word(bytes[end]) {
        end += 1;
    }
    end
}

/// Whether the word at `start..end` is one of the listed keywords written as a name.
fn is_name_use(bytes: &[u8], start: usize, end: usize) -> bool {
    let word = &bytes[start..end];
    let candidate = |list: &[&str]| list.iter().any(|keyword| keyword.as_bytes() == word);
    let statement = candidate(&STATEMENT_NAMES);
    let modifier = word == b"async";
    let awaited = word == b"await";
    let discard = word == b"_";
    if !statement && !modifier && !awaited && !discard && !candidate(&DECLARED_NAMES) {
        return false;
    }
    if start > 0 && matches!(bytes[start - 1], b'.' | b'@') {
        return false;
    }
    let next = next_token(bytes, end);
    if discard {
        // `from _ in xs`: a range variable, which tree-sitter reads as a discard.
        is_keyword(next, &["in"]) && declares_range_variable(&bytes[..start])
    } else if awaited {
        // In async code `await` is never a name, and no operand starts like this.
        next.first().is_some_and(|b| AFTER_AWAIT_NAME.contains(b)) || next.starts_with(b"!=") || is_keyword(next, &["is", "as", "switch"])
    } else if modifier {
        // The `async` modifier is followed by a name, a type, `delegate` or a parameter list.
        next.first().is_some_and(|b| !is_word(*b) && !b"(@".contains(b))
    } else if statement {
        next.first().is_some_and(|b| b"=.([+-?:|^%/!<".contains(b)) && !declares_after_tuple(next)
    } else {
        next.first().is_some_and(|b| b"=;,)".contains(b)) || next.starts_with(b"in") && !next.get(2).is_some_and(|b| is_word(*b))
    }
}

/// Whether the nearest `from`, `join` or `foreach` before a name is one of the query words: the
/// discard of a `foreach` stays one.
fn declares_range_variable(before: &[u8]) -> bool {
    before
        .rsplit(|b| !is_word(*b))
        .find(|word| matches!(*word, b"from" | b"join" | b"foreach"))
        .is_some_and(|word| word != b"foreach")
}

/// Whether `next` starts with one of `words`, whole.
fn is_keyword(next: &[u8], words: &[&str]) -> bool {
    words.iter().any(|word| &next[..word_end(next, 0)] == word.as_bytes())
}

/// Whether `next` is a tuple type and the name it declares, as in `required (int, int) P`: a
/// statement cannot continue with a name after the arguments of a call.
fn declares_after_tuple(next: &[u8]) -> bool {
    if next.first() != Some(&b'(') {
        return false;
    }
    let mut depth = 0_usize;
    let mut tuple = false;
    for (at, byte) in next.iter().enumerate() {
        match byte {
            b'(' | b'<' | b'[' => depth += 1,
            b')' | b'>' | b']' => depth = depth.saturating_sub(1),
            b',' => tuple |= depth == 1,
            _ => {}
        }
        if depth == 0 {
            return tuple && names_after(&next[at + 1..]);
        }
    }
    false
}

/// Whether a name follows the `?` and `[,]` of a type: an index between the brackets makes it an
/// expression.
fn names_after(rest: &[u8]) -> bool {
    let mut rest = next_token(rest, 0);
    let mut in_rank = false;
    while let Some(&byte) = rest.first() {
        match byte {
            b'?' if !in_rank => {}
            b'[' if !in_rank => in_rank = true,
            b']' if in_rank => in_rank = false,
            b',' if in_rank => {}
            _ => return !in_rank && (is_word(byte) || byte == b'@'),
        }
        rest = next_token(rest, 1);
    }
    false
}

/// The bytes from the next token after `from`.
fn next_token(bytes: &[u8], from: usize) -> &[u8] {
    let mut at = from;
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    &bytes[at..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_frontend_core::infrastructure::repair::overwrite;

    /// The text with every name use of every token applied, none when nothing changes.
    fn rename(text: &str) -> Option<String> {
        let tokens = Tokens::of(text);
        let mut out = text.to_owned();
        for at in 0..tokens.count() {
            if let Some(edit) = name_use(&tokens, at) {
                overwrite(&mut out, &edit);
            }
        }
        (out != text).then_some(out)
    }

    #[test]
    fn a_statement_that_starts_with_a_modifier_word_and_an_operator_is_renamed() {
        assert_eq!(rename("partial = 1;").as_deref(), Some("Partial = 1;"));
        assert_eq!(rename("  required.Add(x);").as_deref(), Some("  Required.Add(x);"));
        assert_eq!(rename("record[0] += 1;").as_deref(), Some("Record[0] += 1;"));
        assert_eq!(rename("record<int> x;").as_deref(), Some("Record<int> x;"));
    }

    #[test]
    fn a_modifier_or_record_declaration_keeps_its_keyword() {
        assert_eq!(rename("public partial class A {}"), None);
        assert_eq!(rename("public required int X { get; init; }"), None);
        assert_eq!(rename("record struct P(int X);"), None);
    }

    #[test]
    fn a_declared_name_is_renamed_and_a_with_expression_is_not() {
        assert_eq!(rename("var with = 1;").as_deref(), Some("var With = 1;"));
        assert_eq!(rename("foreach (var or in xs) {}").as_deref(), Some("foreach (var Or in xs) {}"));
        assert_eq!(rename("F(out var and);").as_deref(), Some("F(out var And);"));
        assert_eq!(rename("var b = a with { X = 1 };"), None);
        assert_eq!(rename("if (o is int and > 1) {}"), None);
    }

    #[test]
    fn a_parameter_named_async_is_renamed_and_the_modifier_is_not() {
        assert_eq!(rename("bool F(bool async) { if (async) { } return !async; }").as_deref(), Some("bool F(bool Async) { if (Async) { } return !Async; }"));
        assert_eq!(rename("x = async && F(async: 1);").as_deref(), Some("x = Async && F(Async: 1);"));
        assert_eq!(rename("async Task M() => await F(async x => x, async () => 1, async delegate { });"), None);
    }

    #[test]
    fn await_is_renamed_where_no_operand_can_follow_it() {
        for text in ["await = 1;", "F(await);", "await != 1;", "await is int;", "await as string;", "await switch { };", "x = await;", "await.ToString();"] {
            assert!(rename(text).is_some(), "{text}");
        }
        for text in ["await x;", "await !x;", "await new T();", "await (x);", "await isDone;", "await switched;", "await @is;"] {
            assert_eq!(rename(text), None, "{text}");
        }
    }

    #[test]
    fn a_tuple_type_before_a_name_keeps_the_modifier_and_a_call_is_renamed() {
        for text in ["required (int, int) P;", "partial (int A, (int, int) B)? M();", "required (int, List<int>)[] R;", "required (int, int)[,] R;", "required (int, int) @p;"] {
            assert_eq!(rename(text), None, "{text}");
        }
        for text in ["partial(a, b);", "required(a) x", "record((a, b)) x", "partial(a, b)?.C();", "required(a, b)[0] = 1;", "partial(a, b)[i] = 1;", "partial(a, b"] {
            assert!(rename(text).is_some(), "{text}");
        }
    }

    #[test]
    fn an_underscore_is_renamed_as_a_query_range_variable_and_not_as_a_discard() {
        for text in ["from _ in xs", "from int _ in xs", "join _ in ys", "from List<int> _ in xs"] {
            assert!(rename(text).is_some(), "{text}");
        }
        for text in ["foreach (var _ in xs) {}", "from a in xs select F(() => { foreach (int _ in a) {} });", "F(out _); _ = G();"] {
            assert_eq!(rename(text), None, "{text}");
        }
    }

    #[test]
    fn a_member_access_and_a_longer_word_are_left_alone() {
        assert_eq!(rename("x.partial = 1; partials = 2; @record = 3;"), None);
    }

    #[test]
    fn a_keyword_at_the_end_of_the_text_has_no_next_token_and_is_left_alone() {
        assert_eq!(rename("var with"), None);
        assert_eq!(rename("partial  \n"), None);
    }
}
