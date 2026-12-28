//! `null-guard-throw-helper`: an `if` that only throws an `ArgumentNullException` naming the value
//! it compared with `null`. `ArgumentNullException.ThrowIfNull` says the same in one call.
//!
//! The method came with .NET 6, so every framework the project targets must be `net6.0` or later:
//! .NET Framework, `netstandard`, `netcoreapp`, an earlier `net` and a project whose target is not
//! read report nothing.

use super::framework::targets_net;
use super::shaped::shaped;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The first .NET release that has `ArgumentNullException.ThrowIfNull`.
const THROW_IF_NULL_FROM: u32 = 6;

/// The guard with its `throw` alone, and the guard with the `throw` in a block of its own.
const SHAPES: [&str; 2] = [
    "(if_statement 'if' '(' (boolean_expression (operator_expression $x '==' 'null')) ')' (embedded_statement (expression_statement (operator_expression 'throw' (object_creation_expression 'new' (type_ #ArgumentNullException) '(' (argument_list (argument (primary_expression 'nameof' '(' (argument_list $x) ')'))) ')')) ';')))",
    "(if_statement 'if' '(' (boolean_expression (operator_expression $x '==' 'null')) ')' (embedded_statement (block '{' (statement_list (expression_statement (operator_expression 'throw' (object_creation_expression 'new' (type_ #ArgumentNullException) '(' (argument_list (argument (primary_expression 'nameof' '(' (argument_list $x) ')'))) ')')) ';')) '}')))",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if targets_net(types, THROW_IF_NULL_FROM) { shaped(root, "if_statement", &SHAPES) } else { Vec::new() }
}
