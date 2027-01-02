//! `invalid-format-string`: a call that formats with a composite format string written as a
//! literal that the runtime rejects: an unmatched brace, an item with no index or a non-numeric
//! one, or an alignment that is not a number. The call must be `string.Format`, `Console.Write`
//! or `Console.WriteLine` named by the type, or a call on a receiver the facts know to be a
//! `TextWriter` or a `StringBuilder`; it needs an argument after the format string, so the
//! overloads that print their one string as it is stay alone.

use super::library::{FACT_KINDS, MemberCall, is_type, member_calls, string_literal, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("invalid-format-string", (KINDS, &[FactKind::Type], find)),
];

/// The fewest arguments of a call with a format provider: the provider, the template and a value.
const PROVIDER_FORMAT_ARGS: usize = 3;

pub(super) const KINDS: &[&str] = FACT_KINDS;

/// A kind of receiver that formats, the methods it formats with, and whether a format provider may come first.
struct Formatter {
    /// The type names written for a static call.
    statics: &'static [&'static str],
    /// The library types of a receiver the facts know.
    receivers: &'static [&'static str],
    names: &'static [&'static str],
    provider: bool,
}

const FORMATTERS: [Formatter; 3] = [
    Formatter { statics: &["string", "String", "System.String"], receivers: &[], names: &["Format"], provider: true },
    Formatter { statics: &["Console", "System.Console"], receivers: &["System.IO.TextWriter", "System.IO.StreamWriter", "System.IO.StringWriter"], names: &["Write", "WriteLine"], provider: false },
    Formatter { statics: &[], receivers: &["System.Text.StringBuilder"], names: &["AppendFormat"], provider: true },
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| format_string(c, types).is_some_and(|template| !well_formed(&template)))
        .map(|c| c.node.span)
        .collect()
}

/// The format string literal of a call that formats with it.
fn format_string(call: &MemberCall<'_>, types: &UnitTypeFacts) -> Option<String> {
    let receiver = text(call.receiver);
    let known = type_of(types, call.receiver).map(|t| t.name.as_str());
    let formatter = FORMATTERS.iter().find(|f| {
        f.names.contains(&call.name.as_str()) && (f.statics.contains(&receiver.as_str()) || known.is_some_and(|k| f.receivers.contains(&k)))
    })?;
    // The literal must be a string to the facts: with none, the call is no evidence of what it is.
    let literal = |at: usize| call.args.get(at).filter(|arg| is_type(type_of(types, arg), "System.String")).and_then(|arg| string_literal(arg));
    match (literal(0), literal(1)) {
        (Some(template), _) if call.args.len() >= 2 => Some(template),
        (None, Some(template)) if formatter.provider && call.args.len() >= PROVIDER_FORMAT_ARGS => Some(template),
        _ => None,
    }
}

/// Whether the composite format string is well formed, or cannot be told: an item whose format
/// text holds a brace is left undecided.
fn well_formed(template: &str) -> bool {
    let chars: Vec<char> = template.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        match (chars[at], chars.get(at + 1)) {
            ('{', Some('{')) | ('}', Some('}')) => at += 2,
            ('}', _) => return false,
            ('{', _) => match item_end(&chars, at + 1) {
                Item::Closed(end) => at = end + 1,
                Item::Broken => return false,
                Item::Undecided => return true,
            },
            _ => at += 1,
        }
    }
    true
}

enum Item {
    Closed(usize),
    Broken,
    Undecided,
}

/// Where the item that starts after its opening brace closes, and whether its index and alignment are numbers.
fn item_end(chars: &[char], start: usize) -> Item {
    let Some(close) = chars[start..].iter().position(|c| *c == '}').map(|p| p + start) else { return Item::Broken };
    let inner: String = chars[start..close].iter().collect();
    let (head, format) = inner.split_once(':').map_or((inner.as_str(), ""), |(h, f)| (h, f));
    if format.contains('{') || head.contains('{') {
        return Item::Undecided;
    }
    let (index, alignment) = head.split_once(',').map_or((head, None), |(i, a)| (i, Some(a)));
    let index_ok = !index.trim().is_empty() && index.trim().chars().all(|c| c.is_ascii_digit());
    let alignment_ok = alignment.is_none_or(|a| a.trim().strip_prefix('-').unwrap_or(a.trim()).chars().all(|c| c.is_ascii_digit()) && !a.trim().trim_start_matches('-').is_empty());
    if index_ok && alignment_ok { Item::Closed(close) } else { Item::Broken }
}

#[cfg(test)]
mod tests {
    use super::well_formed;

    #[test]
    fn a_format_string_is_well_formed_when_every_item_has_a_numeric_index() {
        for good in ["{0}", "a{{b}}c {1,-5:N2}", "{0:yyyy-MM-dd}", "no items", "{{}}", "{0,10}"] {
            assert!(well_formed(good), "{good}");
        }
        for bad in ["{", "}", "{0", "{a}", "{}", "{0,x}", "{0,}", "a } b", "{-1}"] {
            assert!(!well_formed(bad), "{bad}");
        }
        assert!(well_formed("{0:{x}}"), "a brace in the format text is left undecided");
    }
}
