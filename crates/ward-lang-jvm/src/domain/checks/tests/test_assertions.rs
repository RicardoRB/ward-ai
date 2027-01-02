//! Java checks on the assertion calls of a test: `assertThrows` over a lambda of several
//! statements or of one statement in a block, and Truth `assertThat` called on a constant.
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The words an import carries when the file belongs to a test.
const TEST_LIBRARIES: [&str; 4] = ["junit", "testng", "assertj", "truth"];
const TRUTH: &str = "com.google.common.truth";

/// The name a call expression calls, `None` for any other expression.
fn called(expression: &SyntaxNode) -> Option<String> {
    kid(kid(expression, "methodCall")?, "identifier").map(text)
}

fn imports_mention(root: &SyntaxNode, words: &[&str]) -> bool {
    kids(root, "importDeclaration")
        .into_iter()
        .filter_map(|import| kid(import, "qualifiedName"))
        .any(|name| {
            let written = text(name);
            words.iter().any(|word| written.contains(word))
        })
}

fn lambda_block(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    kid(kid(kid(argument, "lambdaExpression")?, "lambdaBody")?, "block")
}

/// The body blocks of the lambdas given to `assertThrows` calls, with how many statements each holds.
fn assert_throws_blocks(root: &SyntaxNode) -> Vec<(&SyntaxNode, usize)> {
    visits(root, &|kind| kind == "expression")
        .into_iter()
        .filter(|visit| called(visit.node).is_some_and(|name| name == "assertThrows"))
        .flat_map(|visit| call_arguments(visit.node))
        .filter_map(lambda_block)
        .map(|block| (block, kids(block, "blockStatement").len()))
        .collect()
}

fn hit(root: &SyntaxNode, block: &SyntaxNode) -> Hit {
    let place = Hit::at(block.span);
    if imports_mention(root, &TEST_LIBRARIES) { place } else { place.low() }
}

/// A lambda given to `assertThrows` that holds several statements, so the ones after the first
/// that throws never run.
pub fn assert_throws_multiple_statements() -> FindBoxed {
    Box::new(|root, _| {
        assert_throws_blocks(root).into_iter().filter(|(_, count)| *count > 1).map(|(block, _)| hit(root, block)).collect()
    })
}

fn is_expression_statement(block: &SyntaxNode) -> bool {
    kid(block, "blockStatement")
        .and_then(|statement| kid(statement, "statement"))
        .is_some_and(|statement| statement.children.first().is_some_and(|c| c.kind == "expression") && statement.children.len() == 2)
}

/// A lambda given to `assertThrows` that wraps one expression statement in a block.
pub fn assert_throws_block_to_expression() -> FindBoxed {
    Box::new(|root, _| {
        assert_throws_blocks(root)
            .into_iter()
            .filter(|(block, count)| *count == 1 && is_expression_statement(block))
            .map(|(block, _)| hit(root, block))
            .collect()
    })
}

fn is_constant(expression: &SyntaxNode) -> bool {
    let signed = expression.children.len() == 2
        && matches!(expression.children[0].kind.as_str(), "'-'" | "'+'")
        && expression.children[1].kind == "expression";
    if signed {
        return is_constant(&expression.children[1]);
    }
    kid(expression, "primary").is_some_and(|primary| kid(primary, "literal").is_some())
}

/// `assertThat` of one literal, where the chain that follows asserts on the literal instead of on
/// the value under test.
pub fn truth_constant_asserts() -> FindBoxed {
    Box::new(|root, _| {
        let certain = imports_mention(root, &[TRUTH]);
        let all = all_descendants(root);
        all.iter()
            .copied()
            .filter(|node| node.kind == "expression" && called(node).is_some_and(|name| name == "assertThat"))
            .filter(|call| matches!(call_arguments(call).as_slice(), [only] if is_constant(only)))
            .filter(|call| all.iter().any(|outer| starts_chain(outer, call)))
            .map(|call| if certain { Hit::at(call.span) } else { Hit::at(call.span).low() })
            .collect()
    })
}

/// Whether `outer` is a member access that has `call` as its receiver, as in `call.isEqualTo(x)`.
fn starts_chain(outer: &SyntaxNode, call: &SyntaxNode) -> bool {
    outer.kind == "expression"
        && outer.children.len() >= MEMBER_ACCESS_PARTS
        && outer.children[0].span == call.span
        && outer.children[1].kind == "'.'"
}
