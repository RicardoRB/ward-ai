//! Helpers the integration tests share.

use ward_analysis_api::domain::ir::SyntaxNode;

/// One line per node: indentation, kind and span as `line:column-line:column`, the format of the
/// Java `SpikeTreeDumpTest`.
pub fn dump(node: &SyntaxNode, depth: usize, out: &mut String) {
    let span = node.span;
    out.push_str(&format!(
        "{}{} {}:{}-{}:{}\n",
        "  ".repeat(depth),
        node.kind,
        span.start_line(),
        span.start_column(),
        span.end_line(),
        span.end_column()
    ));
    for child in &node.children {
        dump(child, depth + 1, out);
    }
}
