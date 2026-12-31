//! A string written like an f-string, with `{name}` fields of variables in scope, but without
//! the `f` prefix.
use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use super::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, text, visits};

/// Calls whose string argument is a template that the callee fills in itself, or text that the
/// callee searches for or puts in (`replace`), so braces in it are not fields of the string.
const TEMPLATE_CALLEES: [&str; 26] = [
    "debug", "info", "warning", "warn", "error", "critical", "fatal", "exception", "log", "_",
    "gettext", "ngettext", "pgettext", "npgettext", "gettext_lazy", "ugettext", "format",
    "get", "post", "put", "delete", "patch", "head", "options", "trace", "replace",
];

/// The names that the `{...}` fields of `body` read, or none when a field is not a plain name,
/// a dotted chain or an index of one, or when a brace is unbalanced.
fn field_roots(body: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = body.chars().collect();
    let mut roots = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match (chars[at], chars.get(at + 1)) {
            ('{', Some('{')) | ('}', Some('}')) => at += 2,
            ('}', _) => return None,
            ('{', _) => {
                let close = chars[at..].iter().position(|c| *c == '}')? + at;
                let field: String = chars[at + 1..close].iter().collect();
                if field.contains('{') {
                    return None;
                }
                roots.push(root_of(&field)?);
                at = close + 1;
            }
            _ => at += 1,
        }
    }
    (!roots.is_empty()).then_some(roots)
}

/// Whether the `!` of a field, if it has one before its format specifier, is a conversion that
/// Python knows.
fn converts(field: &str) -> bool {
    let reference = field.split(':').next().unwrap_or_default();
    reference.split_once('!').is_none_or(|(_, conversion)| matches!(conversion, "r" | "s" | "a"))
}

/// The leading name of a field such as `user.name!r:>10`, when the field is a plain reference.
fn root_of(field: &str) -> Option<String> {
    if !converts(field) {
        return None;
    }
    let reference = field.split(['!', ':']).next()?;
    let mut name = String::new();
    let mut rest = "";
    for (index, ch) in reference.char_indices() {
        if ch.is_alphanumeric() || ch == '_' {
            name.push(ch);
        } else {
            rest = &reference[index..];
            break;
        }
    }
    let first = name.chars().next()?;
    let plain = rest.split(['.', '[', ']']).all(|part| part.chars().all(|c| c.is_alphanumeric() || c == '_'));
    (!first.is_ascii_digit() && plain && !name.is_empty()).then_some(name)
}

/// The text between the quotes of a plain string token, when it has no `f` or `b` prefix.
fn plain_body(token: &str) -> Option<&str> {
    let quote = token.find(['"', '\''])?;
    let prefix = &token[..quote];
    if !prefix.chars().all(|c| matches!(c, 'r' | 'R' | 'u' | 'U')) {
        return None;
    }
    let literal = &token[quote..];
    let width = if literal.starts_with("\"\"\"") || literal.starts_with("'''") { TRIPLE_QUOTE_LEN } else { 1 };
    literal.get(width..literal.len().checked_sub(width)?)
}

fn bound(scopes: &UnitScopes, at: usize, name: &str) -> bool {
    let mut current = scopes
        .scopes()
        .iter()
        .filter(|s| s.span.start_offset() <= at && at <= s.span.end_offset() && s.parent.is_some())
        // the module and its only definition cover the same text: the one opened later is inside
        .min_by_key(|s| (s.span.end_offset() - s.span.start_offset(), std::cmp::Reverse(s.id)));
    let inner = current.map(|s| s.id);
    while let Some(scope) = current {
        let found = scope.bindings.iter().any(|b| {
            b.name == name && b.kind != BindingKind::Builtin && (Some(b.scope) != inner || b.visible_from <= at)
        });
        if found {
            return true;
        }
        current = scopes.parent(scope);
    }
    false
}

fn callee_name(call: &SyntaxNode) -> String {
    let source = text(call);
    let head = source.split('(').next().unwrap_or_default();
    head.rsplit('.').next().unwrap_or_default().trim().to_owned()
}

/// Whether the string sits where it is not an f-string by intent: a docstring, the receiver of
/// a method call, the template argument of a call that fills templates, or a string kept in a
/// variable that the file formats with `.format` or fills with `.replace`.
fn intended(chain: &[&SyntaxNode], unit_text: &str, names: &[String]) -> bool {
    let statement = chain.iter().rposition(|n| n.kind == "simple_stmt" || n.kind == "stmt");
    if let (Some(index), Some(string)) = (statement, chain.last())
        && text(chain[index]).trim() == text(string).trim()
    {
        return true;
    }
    chain.windows(2).any(|pair| {
        let head = pair[0].kind == "atom_expr" && pair[0].children.first().is_some_and(|first| std::ptr::eq(first, pair[1]));
        let method = head && pair[0].children.get(1).is_some_and(|t| text(t).starts_with('.'));
        let call = pair[0].kind == "trailer" && text(pair[0]).starts_with('(');
        method || (call && names.iter().any(|name| text(pair[0]).contains(&format!("{name}="))))
    }) || chain.iter().rev().any(|n| {
        n.kind == "atom_expr" && TEMPLATE_CALLEES.contains(&callee_name(n).as_str()) && text(n).contains('(')
            && !chain.last().is_some_and(|s| std::ptr::eq(*n, *s))
    }) || assigned_then_formatted(chain, unit_text, names)
}

fn assigned_then_formatted(chain: &[&SyntaxNode], unit_text: &str, names: &[String]) -> bool {
    let Some(statement) = chain.iter().rev().find(|n| n.kind == "expr_stmt") else { return false };
    let source = text(statement);
    let target = source.split(['=', ':']).next().unwrap_or_default().trim();
    !target.is_empty()
        && (unit_text.contains(&format!("{target}.format"))
            || unit_text.contains(&format!("{target}%"))
            || unit_text.contains(&format!("{target}.substitute"))
            || fills_by_replace(unit_text, target, names))
}

/// Whether the file fills a placeholder of `target` with `target.replace("{name}", ...)`.
fn fills_by_replace(unit_text: &str, target: &str, names: &[String]) -> bool {
    names.iter().any(|name| {
        ["\"", "'"]
            .iter()
            .any(|quote| unit_text.contains(&format!("{target}.replace({quote}{{{name}")))
    })
}

/// A plain string whose `{name}` fields all name variables in scope.
#[must_use]
pub fn missing_f_string_syntax(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = view.scopes_in(&BTreeSet::new());
    let unit_text = text(root);
    visits(root, &|kind| kind == "STRING")
        .into_iter()
        .filter(|visit| visit.parent().is_some_and(|p| p.children.iter().filter(|c| c.kind == "STRING").count() == 1))
        .filter_map(|visit| {
            let token = text(visit.node);
            let roots = field_roots(plain_body(&token)?)?;
            let at = visit.node.span.start_offset();
            let all_bound = roots.iter().all(|name| bound(&scopes, at, name));
            let chain = visit.chain();
            (all_bound && !intended(&chain, &unit_text, &roots)).then(|| Hit::at(visit.node.span))
        })
        .collect()
}
