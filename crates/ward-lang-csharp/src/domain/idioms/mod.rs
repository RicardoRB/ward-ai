//! Syntax rules about how a declaration or a statement is written: names, `async` bodies, null
//! checks, pattern matching, constructors, fields and properties. Each function lists the spans to
//! report. Nothing here resolves a name outside the file, so a rule that needs another file is
//! silent when it cannot tell.

mod async_await;
mod auto_property;
mod coalesce;
mod keyword;
mod local_function;
mod native_call;
mod patterns;
mod primary;
mod readonly_field;
mod top_level;

pub(crate) use async_await::async_method_without_await;
pub(crate) use auto_property::auto_property_preferred;
pub(crate) use coalesce::coalesce_null_check_statement;
pub(crate) use keyword::identifier_matches_keyword;
pub(crate) use local_function::local_function_instead_of_lambda;
pub(crate) use native_call::string_builder_parameter_in_native_call;
pub(crate) use patterns::pattern_matching_over_as_or_is_check;
pub(crate) use primary::primary_constructor_preferred;
pub(crate) use readonly_field::field_could_be_readonly;
pub(crate) use top_level::top_level_statements_preferred;

use crate::domain::syntax::children;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The tokens under `node`, in order.
pub(crate) fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    collect(node, &mut out);
    out
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").cloned().unwrap_or_default());
    }
    node.children.iter().for_each(|c| collect(c, out));
}

/// Whether the tokens under `node` are exactly `expected`.
fn is_tokens(node: &SyntaxNode, expected: &[&str]) -> bool {
    tokens(node).iter().map(String::as_str).eq(expected.iter().copied())
}

/// The statements a statement or block holds: the block's own, or the statement itself.
fn statements_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let node = super::modern::statement(node);
    match node.kind.as_str() {
        "block" => children(node, "statement_list").flat_map(|list| list.children.iter()).map(super::modern::statement).collect(),
        _ => vec![node],
    }
}
