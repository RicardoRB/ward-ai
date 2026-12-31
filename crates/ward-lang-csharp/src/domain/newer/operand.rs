//! Whether the code a match reports accepts the newer form: the throw helpers take numbers, `^`
//! takes a type with a length and an `int` indexer and may not stand in an expression tree, nor may
//! a `u8` literal, and the generic `Enum` methods need an enum that is not a type parameter. A type
//! that neither the facts nor the file tell is not accepted.

use super::declared::Declarations;
use super::form::Form;
use crate::domain::query::{path_to, translated};
use crate::domain::syntax::{children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};

/// The number types, as written and by their names.
const NUMBERS: [&str; 28] = [
    "int", "long", "short", "sbyte", "byte", "uint", "ulong", "ushort", "nint", "nuint", "double", "float", "decimal",
    "Int16", "Int32", "Int64", "SByte", "Byte", "UInt16", "UInt32", "UInt64", "IntPtr", "UIntPtr", "Double", "Single",
    "Decimal", "BigInteger", "Half",
];

/// The types whose `Length` or `Count` an index from the end reads.
const INDEXABLE: [&str; 12] = [
    "string", "String", "Span", "ReadOnlySpan", "List", "IList", "IReadOnlyList", "Collection", "ReadOnlyCollection",
    "ImmutableArray", "ImmutableList", "StringBuilder",
];

pub(super) struct Match<'a> {
    pub root: &'a SyntaxNode,
    pub span: Span,
    pub reported: &'a str,
    pub types: &'a UnitTypeFacts,
    pub declarations: &'a Declarations<'a>,
}

impl Match<'_> {
    pub(super) fn accepts(&self, form: Form) -> bool {
        let path = path_to(self.root, &self.span);
        match form {
            Form::Utf8Literal => !lone_surrogate(self.reported) && !translated(&path, self.types),
            Form::IndexFromEnd => !translated(&path, self.types) && path.last().is_some_and(|found| self.indexes_from_end(found)),
            Form::RangeGuard => path.last().is_some_and(|found| self.guards_a_number(found)),
            Form::EnumGeneric => !names_a_type_parameter(&path, self.reported),
            Form::FileScopedNamespace | Form::ArrayEmpty => true,
        }
    }

    /// Whether `^` can be written for the receiver: by its type where that is known. A receiver of
    /// unknown type read with `Length` is taken to have an `int` indexer; one read with `Count` may
    /// be a dictionary, so the file has to say what it is.
    fn indexes_from_end(&self, access: &SyntaxNode) -> bool {
        let Some(receiver) = access.children.first() else { return false };
        match self.types.type_of(&receiver.span).filter(|ty| simple(&ty.name) != "Nullable") {
            Some(ty) => ty.array_depth > 0 || INDEXABLE.contains(&simple(&ty.name)),
            None => self.written_indexable(receiver.span.start_offset()),
        }
    }

    fn written_indexable(&self, at: usize) -> bool {
        let by_length = !counts(self.reported);
        match self.declarations.written_type(at).map(|written| written.trim_end_matches('?')) {
            None => by_length,
            Some("var") => by_length || self.declarations.initializer(at).is_some_and(|value| builds_a_list(&value)),
            Some(written) => by_length || written.ends_with(']') || INDEXABLE.contains(&simple(written.split('<').next().unwrap_or_default())),
        }
    }

    /// Whether the value compared with zero is a number.
    fn guards_a_number(&self, guard: &SyntaxNode) -> bool {
        let Some(value) = compared(guard) else { return false };
        let number = |ty: &TypeRef| ty.array_depth == 0 && NUMBERS.contains(&simple(&ty.name));
        match self.types.type_of(&value.span) {
            Some(ty) => number(ty),
            None => self.declarations.written_type(value.span.start_offset()).is_some_and(|written| NUMBERS.contains(&simple(written))),
        }
    }
}

/// Whether the index of `….[x.Count - 1]` is read from a count, not a length.
fn counts(reported: &str) -> bool {
    reported.rsplit_once('-').is_some_and(|(before, _)| {
        let before = before.trim_end();
        before.ends_with(".Count") || before.ends_with(".Count()")
    })
}

/// Whether the value, without spaces, is `….ToList()`, `await ….ToListAsync(…)`, with or without
/// `ConfigureAwait`, or `new List<…>…` with nothing called on what it creates.
fn builds_a_list(value: &str) -> bool {
    let value = [".ConfigureAwait(false)", ".ConfigureAwait(true)"].iter().find_map(|end| value.strip_suffix(end)).unwrap_or(value);
    value.ends_with(".ToList()")
        || value.starts_with("await") && value.rsplit_once(".ToListAsync(").is_some_and(|(_, rest)| closes_the_call(rest))
        || value.strip_prefix("newList<").is_some_and(ends_with_the_creation)
}

/// Whether `rest`, what follows `new List<`, ends with the type argument, the call and the
/// initializer: nothing is done with the list created.
fn ends_with_the_creation(rest: &str) -> bool {
    let mut angles = 1_usize;
    let after = rest.char_indices().find_map(|(at, c)| {
        angles = match c {
            '<' => angles + 1,
            '>' => angles - 1,
            _ => angles,
        };
        (angles == 0).then(|| &rest[at + 1..])
    });
    after.and_then(|after| past_the_group(after, '(', ')')).and_then(|after| past_the_group(after, '{', '}')).is_some_and(str::is_empty)
}

/// `text` without the bracketed group it starts with, if it starts with one; none when the group
/// does not close.
fn past_the_group(text: &str, open: char, close: char) -> Option<&str> {
    if !text.starts_with(open) {
        return Some(text);
    }
    let mut depth = 0_usize;
    for (at, c) in text.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(&text[at + 1..]);
            }
        }
    }
    None
}

/// Whether the last `)` of `rest` is the first that closes nothing opened in it.
fn closes_the_call(rest: &str) -> bool {
    let mut open = 0_usize;
    for (at, c) in rest.char_indices() {
        match c {
            '(' => open += 1,
            ')' if open == 0 => return at + 1 == rest.len(),
            ')' => open -= 1,
            _ => {}
        }
    }
    false
}

fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}

/// The left side of the first comparison with `<`, `<=` or `==` under `node`.
fn compared(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if let [left, operator, _] = node.children.as_slice()
        && matches!(text(operator).as_str(), "<" | "<=" | "==")
    {
        return Some(left);
    }
    node.children.iter().find_map(compared)
}

/// Whether the type in `typeof(T)` of `reported` is a type parameter of a declaration around it.
fn names_a_type_parameter(path: &[&SyntaxNode], reported: &str) -> bool {
    let named = reported.split_once("typeof").and_then(|(_, rest)| rest.split_once('(')).and_then(|(_, rest)| rest.split_once(')'));
    let Some((name, _)) = named else { return false };
    path.iter().any(|node| declares_type_parameter(node, name.trim(), PARAMETERS_BELOW))
}

/// How many nodes below a declaration its list of type parameters stands.
const PARAMETERS_BELOW: usize = 2;

/// Whether `node` declares the type parameter `name`; the grammar keeps those of a method as the
/// type arguments of its name.
fn declares_type_parameter(node: &SyntaxNode, name: &str, below: usize) -> bool {
    node.children.iter().any(|inner| match inner.kind.as_str() {
        "type_parameter_list" => writes(inner, name),
        "member_name" => children(inner, "type_argument_list").any(|list| writes(list, name)),
        _ => below > 0 && inner.kind != "member_declaration" && declares_type_parameter(inner, name, below - 1),
    })
}

fn writes(node: &SyntaxNode, name: &str) -> bool {
    text(node) == name || node.children.iter().any(|inner| writes(inner, name))
}

/// The hexadecimal digits of `\u`, `\U` and, at most, `\x`.
const SHORT_ESCAPE: usize = 4;
const LONG_ESCAPE: usize = 8;
const HEX: u32 = 16;
/// The code units that are only half of a pair.
const HIGH_HALVES: std::ops::Range<u32> = 0xD800..0xDC00;
const LOW_HALVES: std::ops::Range<u32> = 0xDC00..0xE000;

/// Whether the string literal holds half of a surrogate pair, which no UTF-8 text can.
fn lone_surrogate(reported: &str) -> bool {
    let mut waiting = false;
    let mut rest = reported;
    while !rest.is_empty() {
        let (unit, after) = next_unit(rest);
        let low = LOW_HALVES.contains(&unit);
        if low != waiting {
            return true;
        }
        waiting = HIGH_HALVES.contains(&unit);
        rest = after;
    }
    waiting
}

/// The code unit that `text` starts with, zero for a character that no half can be, and the rest.
fn next_unit(text: &str) -> (u32, &str) {
    let mut marks = text.chars();
    if marks.next() != Some('\\') {
        return (0, marks.as_str());
    }
    let digits = match marks.next() {
        Some('u') => SHORT_ESCAPE,
        Some('U') => LONG_ESCAPE,
        Some('x') => marks.as_str().chars().take(SHORT_ESCAPE).take_while(char::is_ascii_hexdigit).count(),
        _ => return (0, marks.as_str()),
    };
    let after = marks.as_str();
    let value = after.get(..digits).and_then(|hex| u32::from_str_radix(hex, HEX).ok());
    (value.unwrap_or(0), after.get(digits..).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::lone_surrogate;

    #[test]
    fn only_half_a_surrogate_pair_is_alone() {
        for alone in [r#""\uD800""#, r#""a\uDC00b""#, r#""\uD800x\uDC00""#, r#""\xD800""#] {
            assert!(lone_surrogate(alone), "{alone}");
        }
        for whole in [r#""a""#, r#""\uD83D\uDE00""#, r#""\U0001F600""#, r#""\\uD800""#, r#""\n\x41""#] {
            assert!(!lone_surrogate(whole), "{whole}");
        }
    }
}
