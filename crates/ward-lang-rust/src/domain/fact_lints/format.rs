//! A standard format macro whose arguments are all plain names that could be written inside the
//! format string (`"{}", name` for `"{name}"`). The syntax decides what the arguments are; the
//! compiler's facts say that the macro is the standard one and that the package may capture inline.
use super::usage::spans_noted;
use crate::domain::trees::{child, children, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The format macros and how many arguments come before the format string.
const MACROS: [(&str, usize); 9] = [
    ("format", 0),
    ("print", 0),
    ("println", 0),
    ("eprint", 0),
    ("eprintln", 0),
    ("panic", 0),
    ("format_args", 0),
    ("write", 1),
    ("writeln", 1),
];

/// The note of a macro name whose call may capture inline.
const NOTE: &str = "gate:inline-captures";

struct UninlinedArgs {
    message: String,
}

impl RuleCheck for UninlinedArgs {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["simplePath"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let allowed: BTreeSet<(usize, usize)> = spans_noted(root, &["simplePath"], types, NOTE).iter().map(start).collect();
        if allowed.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        visit(root, &allowed, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn start(span: &Span) -> (usize, usize) {
    (span.start_line(), span.start_column())
}

fn visit(node: &SyntaxNode, allowed: &BTreeSet<(usize, usize)>, found: &mut Vec<Span>) {
    if (node.kind == "macroInvocation" || node.kind == "macroInvocationSemi") && could_capture(node, allowed) {
        found.push(node.span);
    }
    node.children.iter().for_each(|below| visit(below, allowed, found));
}

/// Whether the call is allowed to capture and every argument after its format string is a plain
/// name that a placeholder without a name takes.
fn could_capture(call: &SyntaxNode, allowed: &BTreeSet<(usize, usize)>) -> bool {
    let Some(path) = child(call, "simplePath").filter(|path| allowed.contains(&start(&path.span))) else { return false };
    let macro_name = text(path);
    let Some(&(_, skipped)) = MACROS.iter().find(|(name, _)| *name == macro_name) else { return false };
    let arguments = child(call, "delimTokenTree").unwrap_or(call);
    if child(arguments, "macroNamedArgument").is_some() {
        return false;
    }
    let mut expressions = children(arguments, "expression").skip(skipped);
    let Some(format) = expressions.next().and_then(literal) else { return false };
    let names: Vec<&SyntaxNode> = expressions.collect();
    !names.is_empty() && names.iter().all(|argument| is_name(argument)) && placeholders_take(&format, names.len())
}

/// The text of a plain or raw string literal.
fn literal(expression: &SyntaxNode) -> Option<String> {
    only_leaf(expression).filter(|leaf| matches!(leaf.kind.as_str(), "STRING_LITERAL" | "RAW_STRING_LITERAL")).map(text)
}

/// Whether the expression is one identifier: no keyword, no raw identifier, no path or field.
fn is_name(expression: &SyntaxNode) -> bool {
    only_leaf(expression).is_some_and(|leaf| leaf.kind == "NON_KEYWORD_IDENTIFIER")
}

/// The leaf of a node that holds one and nothing else.
fn only_leaf(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [] => Some(node),
        [one] => only_leaf(one),
        _ => None,
    }
}

/// Whether the placeholders without a name, by order or by index, take exactly the `count`
/// arguments. A width or precision taken by position (`.*`, `1$`) cannot be written inline.
fn placeholders_take(format: &str, count: usize) -> bool {
    let mut taken = BTreeSet::new();
    let mut next = 0;
    let mut rest = format;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(escaped) = after.strip_prefix('{') {
            rest = escaped;
            continue;
        }
        let Some(close) = after.find('}') else { return false };
        let (argument, spec) = after[..close].split_once(':').unwrap_or((&after[..close], ""));
        if spec.contains(".*") || positional_parameter(spec) {
            return false;
        }
        if argument.is_empty() {
            taken.insert(next);
            next += 1;
        } else if let Ok(index) = argument.parse::<usize>() {
            taken.insert(index);
        }
        rest = &after[close + 1..];
    }
    taken.iter().copied().eq(0..count)
}

/// Whether a width or precision of the spec names an argument by its position, as `1$` does.
fn positional_parameter(spec: &str) -> bool {
    spec.match_indices('$').any(|(at, _)| {
        let name = spec[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default();
        // A leading `0` is the flag that pads with zeros, not part of the name.
        name.trim_start_matches('0').chars().next().is_none_or(|first| first.is_ascii_digit())
    })
}

/// A format macro whose plain-name arguments could sit inside its format string.
#[must_use]
pub fn uninlined_format_args(message: String) -> Box<dyn RuleCheck> {
    Box::new(UninlinedArgs { message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_must_take_every_argument_and_no_width_by_position() {
        assert!(placeholders_take("{} {:?}", 2));
        assert!(placeholders_take("{1} {0} {0:>w$}", 2));
        assert!(placeholders_take("{{}} {named} {}", 1));
        assert!(!placeholders_take("{}", 2), "an argument no placeholder takes");
        assert!(!placeholders_take("{} {:1$}", 2));
        assert!(!placeholders_take("{:.*}", 2));
        assert!(!placeholders_take("{0:01$}", 1));
        assert!(!placeholders_take("{{}}", 1));
    }
}
