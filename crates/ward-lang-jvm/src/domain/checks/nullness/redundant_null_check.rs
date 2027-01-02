//! A null check before `instanceof`.
use crate::domain::checks::node_readers::{has};
use crate::domain::tree_shapes::BINARY_PARTS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

fn is_simple_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn null_checked(left: &SyntaxNode) -> Option<String> {
    let spelled = text(left);
    let name = spelled
        .strip_suffix("!=null")
        .or_else(|| spelled.strip_prefix("null!="))?;
    (has(left, "'!='") && is_simple_name(name)).then(|| name.to_owned())
}

/// `x != null && x instanceof T`: the null check adds nothing.
pub fn redundant_null_check() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| e.children.len() == BINARY_PARTS && e.children[1].kind == "'&&'")
            .filter(|e| {
                let right = &e.children[2];
                null_checked(&e.children[0]).is_some_and(|name| {
                    has(right, "'instanceof'") && right.children.first().is_some_and(|c| text(c) == name)
                })
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}
