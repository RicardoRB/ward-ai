//! Format macros whose named arguments are consumed by placeholders without a name.
use super::Found;
use crate::domain::trees::{child, children, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;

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

pub(super) fn named_arguments_used_positionally(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if (node.kind == "macroInvocation" || node.kind == "macroInvocationSemi") && consumes_names(node) {
        found.push(Found::sure(node.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn consumes_names(call: &SyntaxNode) -> bool {
    let macro_name = child(call, "simplePath").map(text);
    let Some(skipped) = MACROS.iter().find(|(n, _)| Some(*n) == macro_name.as_deref()).map(|(_, s)| *s) else {
        return false;
    };
    let arguments = child(call, "delimTokenTree").unwrap_or(call);
    let expressions: Vec<&SyntaxNode> = children(arguments, "expression").skip(skipped).collect();
    let named = children(arguments, "macroNamedArgument").filter(|a| child(a, "identifier").is_some_and(|i| !name(i).is_empty()));
    let Some(format) = expressions.first().and_then(|e| literal(e)) else {
        return false;
    };
    named.count() > 0 && implicit_placeholders(&format) > expressions.len() - 1
}

/// The text of a plain string literal, without its quotes.
fn literal(expression: &SyntaxNode) -> Option<String> {
    let spelled = text(expression);
    spelled.strip_prefix('"').and_then(|s| s.strip_suffix('"')).map(str::to_owned)
}

/// How many arguments the placeholders without an index or a name take, `.*` precisions included.
fn implicit_placeholders(format: &str) -> usize {
    let mut taken = 0;
    let mut rest = format;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(escaped) = after.strip_prefix('{') {
            rest = escaped;
            continue;
        }
        let Some(close) = after.find('}') else { break };
        let (argument, spec) = after[..close].split_once(':').unwrap_or((&after[..close], ""));
        taken += usize::from(argument.is_empty()) + usize::from(spec.contains(".*"));
        rest = &after[close + 1..];
    }
    taken
}
