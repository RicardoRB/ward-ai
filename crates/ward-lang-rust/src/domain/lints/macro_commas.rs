//! A comma after the last argument of a format macro that is written on one line.
use super::Found;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The macros that read their arguments as a format string and its values.
const FORMAT_MACROS: [&str; 12] = [
    "format", "print", "println", "eprint", "eprintln", "write", "writeln", "format_args", "panic", "unreachable",
    "todo", "unimplemented",
];

/// A comma after the last argument of a one-line format macro.
pub(crate) fn unnecessary_trailing_comma(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if matches!(node.kind.as_str(), "macroInvocationSemi" | "macroInvocation") {
        found.extend(trailing_comma(node));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The comma before the closing delimiter of a call of a format macro, when it shares its line with the delimiter and
/// with the argument before it.
fn trailing_comma(call: &SyntaxNode) -> Option<Found> {
    let name = child(call, "simplePath").map(text)?;
    if !FORMAT_MACROS.contains(&name.rsplit("::").next().unwrap_or_default()) {
        return None;
    }
    // a macro written as a statement has its delimiters among its children, any other one in a token tree
    let tokens = child(call, "delimTokenTree").unwrap_or(call);
    let close = tokens.children.iter().rposition(|c| matches!(c.kind.as_str(), "')'" | "']'" | "'}'"))?;
    let [.., argument, comma, closing] = &tokens.children[..=close] else { return None };
    let on_one_line = comma.span.start_line() == closing.span.start_line()
        && argument.span.end_line() == comma.span.start_line();
    (comma.kind == "','" && argument.kind == "expression" && on_one_line).then(|| Found::sure(comma.span))
}
