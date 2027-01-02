//! The rules on the logger calls `logger.LogInformation(...)` and its siblings: the call itself
//! (`logger-message-delegate-preferred`), a template that is not a constant
//! (`logging-template-not-static`), a template with a malformed placeholder
//! (`logging-template-malformed`, `logging-placeholder-name-pascal-case`) and a placeholder count that differs from the arguments
//! (`format-argument-count-mismatch`, with `string.Format`). The receiver must be known to be an
//! `ILogger`, and the template must be written as a string.

use super::library::{FACT_KINDS, MemberCall, core, interpolation_with_holes, is_stringish, is_type, member_calls, string_literal, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("logger-message-delegate-preferred", (KINDS, &[FactKind::Type], delegate_preferred)),
    ("logging-template-not-static", (KINDS, &[FactKind::Type], template_not_static)),
    ("logging-placeholder-name-pascal-case", (KINDS, &[FactKind::Type], placeholder_not_pascal_case)),
    ("logging-template-malformed", (KINDS, &[FactKind::Type], template_malformed)),
    ("format-argument-count-mismatch", (KINDS, &[FactKind::Type], argument_count)),
];

/// How many leading arguments of a log call are searched for the template: a level, an event id, an exception or the template.
const TEMPLATE_SEARCH_LIMIT: usize = 3;

pub(super) const KINDS: &[&str] = FACT_KINDS;
const LEVELS: [&str; 6] = ["LogTrace", "LogDebug", "LogInformation", "LogWarning", "LogError", "LogCritical"];
const LOGGER: &str = "Microsoft.Extensions.Logging.ILogger";

/// A logger call and the index of its message template among the arguments.
pub(super) struct LogCall<'a> {
    pub call: MemberCall<'a>,
    pub template: usize,
}

pub(super) fn log_calls<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<LogCall<'a>> {
    member_calls(root)
        .into_iter()
        .filter(|c| LEVELS.contains(&c.name.as_str()) && is_type(type_of(types, c.receiver), LOGGER))
        .filter_map(|call| template_index(&call, types).map(|template| LogCall { call, template }))
        .collect()
}

/// The first argument that is the template: an event id or an exception may come before it.
fn template_index(call: &MemberCall<'_>, types: &UnitTypeFacts) -> Option<usize> {
    for (at, arg) in call.args.iter().enumerate().take(TEMPLATE_SEARCH_LIMIT) {
        match type_of(types, arg) {
            Some(ty) if ty.array_depth == 0 && (ty.name == "System.String") => return Some(at),
            Some(ty) if ty.name == "Microsoft.Extensions.Logging.EventId" || ty.name.ends_with("Exception") => {}
            Some(_) => return None,
            None if is_stringish(arg) || text(core(arg)).starts_with("string.Format(") => return Some(at),
            None => return None,
        }
    }
    None
}

pub(super) fn delegate_preferred(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    log_calls(root, types).iter().map(|c| c.call.node.span).collect()
}

pub(super) fn template_not_static(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    log_calls(root, types).iter().filter(|c| varies(c.call.args[c.template])).map(|c| c.call.node.span).collect()
}

/// A template made at run time: an interpolation with a hole, a call, or a `+` that has one of
/// them as an operand. A name or a member may be a constant, so it decides nothing.
fn varies(arg: &SyntaxNode) -> bool {
    let inner = core(arg);
    match inner.children.as_slice() {
        [left, plus, right] if text(plus) == "+" => varies(left) || varies(right),
        [_, open, ..] if inner.kind == "primary_expression" && text(open) == "(" => true,
        _ => interpolation_with_holes(inner),
    }
}

/// A placeholder of a template, as `{Name,align:format}`.
pub(super) struct Hole {
    pub name: String,
}

/// The holes of a template, or none when a brace is not part of a well formed hole.
pub(super) fn holes(template: &str) -> Option<Vec<Hole>> {
    let chars: Vec<char> = template.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '{' if chars.get(at + 1) == Some(&'{') => at += 2,
            '}' if chars.get(at + 1) == Some(&'}') => at += 2,
            '}' => return None,
            '{' => {
                let end = chars[at + 1..].iter().position(|c| *c == '}' || *c == '{')?;
                if chars[at + 1 + end] == '{' {
                    return None;
                }
                let inner: String = chars[at + 1..at + 1 + end].iter().collect();
                let name: String = inner.chars().take_while(|c| *c != ',' && *c != ':').collect();
                found.push(Hole { name: name.trim_start_matches(['@', '$']).to_owned() });
                at += end + 2;
            }
            _ => at += 1,
        }
    }
    Some(found)
}

pub(super) fn template_malformed(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for log in log_calls(root, types) {
        let Some(template) = string_literal(log.call.args[log.template]) else { continue };
        let bad = holes(&template).is_none_or(|list| list.iter().any(|h| h.name.is_empty() || is_number(&h.name)));
        if bad && !template.is_empty() {
            found.push(log.call.node.span);
        }
    }
    found
}

fn is_number(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_digit())
}

/// A well formed template with a named placeholder that does not start with a capital letter. A
/// number or a broken brace belongs to `template_malformed`.
pub(super) fn placeholder_not_pascal_case(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for log in log_calls(root, types) {
        let Some(template) = string_literal(log.call.args[log.template]) else { continue };
        let Some(list) = holes(&template) else { continue };
        if list.iter().any(|h| !h.name.is_empty() && !is_number(&h.name) && !h.name.starts_with(|c: char| c.is_uppercase())) {
            found.push(log.call.node.span);
        }
    }
    found
}

pub(super) fn argument_count(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found: Vec<Span> = Vec::new();
    for log in log_calls(root, types) {
        let Some(template) = string_literal(log.call.args[log.template]) else { continue };
        let Some(list) = holes(&template) else { continue };
        let rest = &log.call.args[log.template + 1..];
        let one_array = rest.len() == 1 && type_of(types, rest[0]).is_none_or(|t| t.array_depth > 0 || t.name == "System.Object");
        if !one_array && rest.len() != list.len() {
            found.push(log.call.node.span);
        }
    }
    found.extend(string_format(root, types));
    found
}

/// `string.Format("...{0}...", a, b)` with a number of arguments other than the items need.
fn string_format(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "Format" && text(c.receiver) == "string")
        .filter_map(|c| {
            let template = string_literal(c.args.first()?)?;
            let needed = indexed_items(&template)?;
            let rest = &c.args[1..];
            // With no type fact at all a call of `string.Format` is no evidence the project is understood.
            if rest.is_empty() || rest.iter().any(|a| type_of(types, a).is_none()) {
                return None;
            }
            let one_unknown = rest.len() == 1 && type_of(types, rest[0]).is_none_or(|t| t.array_depth > 0 || t.name == "System.Object");
            (!one_unknown && rest.len() != needed).then_some(c.node.span)
        })
        .collect()
}

/// How many arguments the indexed items `{0}`, `{1,5:N2}` of a format string need, or none when
/// a brace is not part of a well formed item.
fn indexed_items(template: &str) -> Option<usize> {
    let list = holes(template)?;
    let mut needed = 0;
    for hole in list {
        let index: usize = hole.name.trim().parse().ok()?;
        needed = needed.max(index + 1);
    }
    Some(needed)
}
