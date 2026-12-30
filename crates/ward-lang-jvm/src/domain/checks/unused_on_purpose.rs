//! A call whose result the code cannot use: it programs or verifies a mock, it is expected to
//! throw, or its type `java.lang.Void` has no value.
use super::jnodes::{kid, kids};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const BLOCK_STATEMENT: &str = "blockStatement";
const MOCKING: [&str; 3] = ["verify", "when", "should"];
/// Methods that run the lambda they are given and expect it to throw.
const THROW_ASSERTIONS: [&str; 7] = [
    "assertThrows",
    "assertThrowsExactly",
    "expectThrows",
    "assertThatThrownBy",
    "isThrownBy",
    "assertThrownBy",
    "assertFailsWith",
];

/// Whether dropping the result of the call at `visit` is the point of the code around it.
#[must_use]
pub fn unused_on_purpose(visit: &Visit, types: &UnitTypeFacts) -> bool {
    returns_void_object(visit, types)
        || on_a_mock(visit.node, types)
        || in_throwing_lambda(&visit.ancestors)
        || before_fail(&visit.ancestors)
        || expected_by_rule(&visit.ancestors, types)
        || expected_by_test(&visit.ancestors)
}

fn returns_void_object(visit: &Visit, types: &UnitTypeFacts) -> bool {
    types
        .call_target(&visit.node.span)
        .and_then(|target| target.return_type.as_ref())
        .is_some_and(|ty| ty.name == "java.lang.Void" && ty.array_depth == 0)
}

/// `verify(mock).call()` and `doReturn(x).when(mock).call()`.
fn on_a_mock(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    call.children
        .first()
        .filter(|part| part.kind == EXPRESSION)
        .and_then(|receiver| types.call_target(&receiver.span))
        .is_some_and(|source| {
            MOCKING.contains(&source.name.as_str())
                && source
                    .declaring_type
                    .as_ref()
                    .is_some_and(|owner| owner.name.starts_with("org.mockito."))
        })
}

fn called(method_call: &SyntaxNode) -> Option<String> {
    kid(method_call, "identifier").map(text)
}

fn in_throwing_lambda(ancestors: &[&SyntaxNode]) -> bool {
    let mut up = ancestors.iter().rev();
    let lambda = up.by_ref().find(|node| {
        matches!(node.kind.as_str(), "lambdaExpression" | "classBody" | "methodDeclaration")
    });
    lambda.is_some_and(|node| node.kind == "lambdaExpression")
        && up
            .find(|node| !matches!(node.kind.as_str(), EXPRESSION | "expressionList" | "arguments"))
            .filter(|node| node.kind == "methodCall")
            .and_then(|node| called(node))
            .is_some_and(|name| THROW_ASSERTIONS.contains(&name.as_str()))
}

/// The statements of the block the call is a statement of, the place of that statement among them,
/// and what holds the block.
fn statement_in_block<'a>(ancestors: &[&'a SyntaxNode]) -> Option<(Vec<&'a SyntaxNode>, usize, usize)> {
    let at = ancestors.len().checked_sub(3)?;
    let (block, holder) = (ancestors[at], ancestors[at + 1]);
    if block.kind != "block" || holder.kind != BLOCK_STATEMENT {
        return None;
    }
    let statements = kids(block, BLOCK_STATEMENT);
    let index = statements.iter().position(|s| s.span == holder.span)?;
    Some((statements, index, at))
}

/// The method call a block statement consists of.
fn statement_call(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    kid(kid(statement, "statement")?, EXPRESSION)
}

/// `try { call(); fail(); }`: reaching the end of the call is the failure.
fn before_fail(ancestors: &[&SyntaxNode]) -> bool {
    statement_in_block(ancestors).is_some_and(|(statements, index, block)| {
        let in_try = block > 0
            && ancestors[block - 1]
                .children
                .first()
                .is_some_and(|first| first.kind == "'try'");
        in_try
            && statements
                .get(index + 1)
                .and_then(|next| statement_call(next))
                .and_then(|call| kid(call, "methodCall"))
                .and_then(called)
                .is_some_and(|name| name == "fail")
    })
}

/// The last statement of a method that told an `ExpectedException` rule what it throws.
fn expected_by_rule(ancestors: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    statement_in_block(ancestors).is_some_and(|(statements, index, _)| {
        index + 1 == statements.len()
            && statements[..index]
                .iter()
                .filter_map(|statement| statement_call(statement))
                .any(|call| expects(call, types))
    })
}

fn expects(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let named = kid(call, "methodCall")
        .and_then(called)
        .is_some_and(|name| name.starts_with("expect"));
    named
        && kid(call, EXPRESSION)
            .and_then(|receiver| types.type_of(&receiver.span))
            .is_some_and(|ty| ty.name == "org.junit.rules.ExpectedException")
}

/// The only statement of a `@Test(expected = ...)` method.
fn expected_by_test(ancestors: &[&SyntaxNode]) -> bool {
    let Some((statements, _, block)) = statement_in_block(ancestors) else {
        return false;
    };
    let body = block > 0 && ancestors[block - 1].kind == "methodBody";
    body && statements.len() == 1
        && ancestors[..block]
            .iter()
            .rev()
            .find(|node| node.kind == "classBodyDeclaration")
            .is_some_and(|member| {
                kids(member, "modifier").iter().any(|modifier| {
                    let written = text(modifier);
                    (written.starts_with("@Test(") || written.starts_with("@org.junit.Test("))
                        && written.contains("expected=")
                })
            })
}
