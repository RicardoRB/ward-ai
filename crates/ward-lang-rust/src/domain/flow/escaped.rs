//! The values that a log or formatting macro writes with `Debug`, which escapes their line breaks,
//! marked by a site that only a specification that asks for it reads as a sanitizer. A value is
//! marked only when the whole macro call can be read; anything else is left as it is written.

use super::sites::joined;
use crate::domain::placeholders::{Named, Placeholder, placeholders};
use crate::domain::scopes::inside;
use crate::domain::trees::{child, children, find, is_token, leaves, name, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

/// The name of the site whose arguments are written with their line breaks escaped.
const DEBUG_WRITTEN: &str = "<debug-written>";
const LOG_MACROS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];
const TEXT_MACROS: [&str; 2] = ["format", "format_args"];
const STRINGS: [&str; 2] = ["STRING_LITERAL", "RAW_STRING_LITERAL"];
/// The modifiers of a key-value of the `log` crate that write the value with `Debug`.
const DEBUG_MODIFIERS: [&str; 2] = ["?", "debug"];

/// An argument of a format string, by name when it has one; without a span it is never marked.
struct Argument {
    name: Option<String>,
    value: Option<Span>,
}

/// The mark of the values that the macro call `node` writes with `Debug` only.
pub(super) fn debug_written(node: &SyntaxNode) -> Option<FlowSite> {
    let path = text(child(node, "simplePath")?);
    let called = path.rsplit_once("::").map_or(path.as_str(), |(_, called)| called);
    let inside = child(node, "delimTokenTree").unwrap_or(node);
    let written = if LOG_MACROS.contains(&called) {
        logged(inside)
    } else if TEXT_MACROS.contains(&called) {
        formatted(inside)
    } else {
        Vec::new()
    };
    (!written.is_empty()).then(|| FlowSite {
        kind: FlowSiteKind::QueryPart,
        name: DEBUG_WRITTEN.into(),
        qualifier: "".into(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: written.into(),
        span: node.span,
    })
}

/// The marks of `format!` and `format_args!`, whose arguments are parsed.
fn formatted(macro_inside: &SyntaxNode) -> Vec<Span> {
    let mut expressions = children(macro_inside, "expression");
    let Some(format) = expressions.next().and_then(literal) else {
        return Vec::new();
    };
    let positional = expressions.map(|e| Argument { name: None, value: (!calls(e)).then_some(e.span) });
    let named = children(macro_inside, "macroNamedArgument").map(|a| Argument {
        name: child(a, "identifier").map(name),
        value: child(a, "expression").filter(|e| !calls(e)).map(|e| e.span),
    });
    written_with_debug(format, &positional.chain(named).collect::<Vec<_>>())
}

/// Whether `expression` calls something, which may itself log a value that it takes.
fn calls(expression: &SyntaxNode) -> bool {
    is_token(expression, "'('") || expression.kind == "macroInvocation" || expression.children.iter().any(calls)
}

/// The marks of a log macro, whose arguments are tokens: the fields and options before the format
/// string, then the format string and its arguments.
fn logged(macro_inside: &SyntaxNode) -> Vec<Span> {
    let pieces = pieces(macro_inside);
    let mut marks = Vec::new();
    for (at, piece) in pieces.iter().enumerate() {
        if let [only] = piece.as_slice()
            && let Some(format) = literal(only)
        {
            let arguments: Vec<Argument> = pieces[at + 1..].iter().map(|p| argument(p)).collect();
            marks.extend(written_with_debug(format, &arguments));
            break;
        }
        match field(piece) {
            Some(mark) => marks.extend(mark),
            None => break,
        }
    }
    marks
}

/// The tokens and delimited groups between the top-level commas and semicolons of a token tree.
fn pieces(macro_inside: &SyntaxNode) -> Vec<Vec<&SyntaxNode>> {
    let mut found = vec![Vec::new()];
    for unit in children(macro_inside, "tokenTree").flat_map(|tree| tree.children.iter()) {
        if matches!(text(unit).as_str(), "," | ";") {
            found.push(Vec::new());
        } else if let Some(piece) = found.last_mut() {
            piece.push(unit);
        }
    }
    found.retain(|piece| !piece.is_empty());
    found
}

/// What a piece before the format string is: a field or an option, with what it writes with
/// `Debug`; `None` when it may be anything else, such as a format string built by `concat!`.
fn field(piece: &[&SyntaxNode]) -> Option<Option<Span>> {
    let words: Vec<String> = piece.iter().map(|unit| text(unit)).collect();
    let first = words.first()?;
    if first == "?" {
        return Some(span_of(&piece[1..]));
    }
    if first == "%" || first.starts_with('{') {
        return Some(None);
    }
    if !is_word(first) && literal(piece[0]).is_none() {
        return None;
    }
    let key = key_length(&words);
    match words.get(key).map(String::as_str) {
        None => Some(None),
        Some("=") if words.get(key + 1).is_some_and(|w| w == "?") => Some(span_of(&piece[key + 2..])),
        Some("=") => Some(None),
        Some(":") => Some(modified(piece, &words, key)),
        Some(_) => None,
    }
}

/// How many tokens the key of a field takes: a word or a literal, and the `.name`s after it.
fn key_length(words: &[String]) -> usize {
    let mut length = 1;
    while words.get(length).is_some_and(|w| w == ".") && words.get(length + 1).is_some_and(|w| is_word(w)) {
        length += 2;
    }
    length
}

/// What a `key:modifier` or `key:modifier = value` writes with `Debug`; `colon` is after the key.
fn modified(piece: &[&SyntaxNode], words: &[String], colon: usize) -> Option<Span> {
    if !words.get(colon + 1).is_some_and(|w| DEBUG_MODIFIERS.contains(&w.as_str())) {
        return None;
    }
    match words.get(colon + 2).map(String::as_str) {
        None => span_of(&piece[..colon]),
        Some("=") => span_of(&piece[colon + 3..]),
        Some(_) => None,
    }
}

/// An argument of the format string of a log macro, `name = value` or a value.
fn argument(piece: &[&SyntaxNode]) -> Argument {
    match piece {
        [key, equals, value @ ..] if text(equals) == "=" && is_word(&text(key)) => Argument {
            name: Some(text(key).trim_start_matches("r#").to_owned()),
            value: span_of(value),
        },
        _ => Argument { name: None, value: span_of(piece) },
    }
}

fn is_word(written: &str) -> bool {
    written.starts_with(|c: char| c == '_' || c.is_alphabetic())
}

fn span_of(units: &[&SyntaxNode]) -> Option<Span> {
    let (first, last) = (units.first()?, units.last()?);
    Some(joined(first.span, last.span))
}

/// The string literal that `node` is as a whole.
fn literal(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    if found.len() != 1 {
        return None;
    }
    STRINGS.iter().find_map(|kind| find(node, kind))
}

/// The spans of the arguments and captured names that every placeholder of `format` that writes
/// them writes with `Debug`. Nothing when the placeholders and the arguments do not fit, as the
/// compiler requires them to, so the tokens may have been split wrongly.
fn written_with_debug(format: &SyntaxNode, arguments: &[Argument]) -> Vec<Span> {
    let spelled: Vec<char> = text(format).chars().collect();
    let Some(open) = spelled.iter().position(|c| *c == '"') else {
        return Vec::new();
    };
    let Some(close) = spelled.iter().rposition(|c| *c == '"').filter(|close| *close > open) else {
        return Vec::new();
    };
    let Some(found) = placeholders(&spelled[open + 1..close], spelled[0] == 'r') else {
        return Vec::new();
    };
    let Some(uses) = Uses::of(&found, arguments) else {
        return Vec::new();
    };
    let captured = uses.captured.iter().map(|(name, at)| {
        inside(format.span, &spelled, open + 1 + at, open + 1 + at + name.chars().count())
    });
    let taken = arguments.iter().enumerate().filter(|(index, _)| uses.debug.get(index) != Some(&false));
    taken.filter_map(|(_, argument)| argument.value).chain(captured).collect()
}

/// How the placeholders of one format string use its arguments.
#[derive(Default)]
struct Uses<'a> {
    /// Whether every placeholder that writes the value of an argument writes it with `Debug`.
    debug: BTreeMap<usize, bool>,
    /// The names written with `Debug` that are no argument, with where each starts.
    captured: Vec<(&'a str, usize)>,
    /// The arguments read as a value or as a width or precision.
    read: BTreeMap<usize, ()>,
    next: usize,
}

impl<'a> Uses<'a> {
    /// `None` unless every argument is read and every index read has an argument.
    fn of(found: &'a [Placeholder], arguments: &[Argument]) -> Option<Self> {
        let mut uses = Self::default();
        for placeholder in found {
            uses.add(placeholder, arguments);
        }
        (uses.read.keys().copied().eq(0..arguments.len())).then_some(uses)
    }

    fn add(&mut self, placeholder: &'a Placeholder, arguments: &[Argument]) {
        for count in &placeholder.counts {
            if let Some(index) = self.index(count, arguments) {
                self.read.insert(index, ());
            }
        }
        if placeholder.star {
            self.read.insert(self.next, ());
            self.next += 1;
        }
        match (self.index(&placeholder.value, arguments), &placeholder.value) {
            (Some(index), _) => {
                self.read.insert(index, ());
                *self.debug.entry(index).or_insert(true) &= placeholder.debug;
            }
            (None, Named::Name { name, at }) if placeholder.debug => self.captured.push((name, *at)),
            (None, _) => {}
        }
    }

    /// The argument that `named` names; none for a captured variable.
    fn index(&mut self, named: &Named, arguments: &[Argument]) -> Option<usize> {
        match named {
            Named::Next => {
                self.next += 1;
                Some(self.next - 1)
            }
            Named::Index(index) => Some(*index),
            Named::Name { name, .. } => arguments.iter().position(|a| a.name.as_deref() == Some(name.as_str())),
        }
    }
}
