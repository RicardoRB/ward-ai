//! Java checks on local variables declared with `var`.
use crate::domain::tree_shapes::CAST_PARTS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const PRIMITIVE_LITERALS: [&str; 4] = ["integerLiteral", "floatLiteral", "BOOL_LITERAL", "CHAR_LITERAL"];

/// Whether an expression is written as a primitive value: a number, boolean or char literal, such
/// a literal with a sign, or a cast to a primitive type.
fn is_primitive_value(expression: &SyntaxNode) -> bool {
    let parts = &expression.children;
    if parts.len() == 2 && matches!(parts[0].kind.as_str(), "'-'" | "'+'" | "'~'" | "'!'") {
        return is_primitive_value(&parts[1]);
    }
    if parts.len() == CAST_PARTS && parts[0].kind == "'('" {
        return parts[1].children.len() == 1 && parts[1].child("primitiveType").is_some();
    }
    expression.child("primary")
        .and_then(|primary| primary.child("literal"))
        .is_some_and(|literal| literal.children.iter().any(|c| PRIMITIVE_LITERALS.contains(&c.kind.as_str())))
}

/// A `var` local whose initializer is a primitive literal or a cast to a primitive type, where the
/// type name `int`, `long` or `double` is as short as `var` and says more.
pub fn var_with_primitive() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "localVariableDeclaration")
            .into_iter()
            .filter(|v| v.node.child("'var'").is_some())
            .filter(|v| v.node.child("expression").is_some_and(is_primitive_value))
            .filter_map(|v| v.node.child("'var'").map(|keyword| Hit::at(keyword.span)))
            .collect()
    })
}
