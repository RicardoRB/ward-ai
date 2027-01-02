//! The `magic-number` check: a numeric literal that is not part of a constant.
use crate::domain::radix::{HEX_RADIX, OCTAL_RADIX};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

const LITERALS: [&str; 6] = [
    "DECIMAL_LITERAL",
    "HEX_LITERAL",
    "OCT_LITERAL",
    "BINARY_LITERAL",
    "FLOAT_LITERAL",
    "HEX_FLOAT_LITERAL",
];
const DECLARATIONS: [&str; 4] = [
    "variableDeclarator",
    "constantDeclarator",
    "enumConstant",
    "localVariableDeclaration",
];
const WAIVED: [&str; 12] = [
    "primary",
    "methodCall",
    "arguments",
    "expressionList",
    "creator",
    "classCreatorRest",
    "arrayInitializer",
    "variableInitializer",
    "typeType",
    "literal",
    "integerLiteral",
    "floatLiteral",
];
const BLOCKING: [&str; 5] = ["'['", "'!'", "'~'", "'++'", "'--'"];
const LOCAL: &str = "localVariableDeclaration";
const MEMBER: &str = "classBodyDeclaration";

/// The value of a number written in source, `None` when it is not one.
#[must_use]
pub fn value(literal: &str) -> Option<f64> {
    let cleaned = literal.replace('_', "");
    let hex = cleaned.len() > 1 && cleaned[..2].eq_ignore_ascii_case("0x");
    let digits = if hex {
        cleaned.trim_end_matches(['l', 'L'])
    } else {
        cleaned.trim_end_matches(['l', 'L', 'f', 'F', 'd', 'D'])
    };
    let integer = |from: usize, radix: u32| {
        i64::from_str_radix(&digits[from..], radix)
            .ok()
            .map(|n| n as f64)
    };
    let prefixed = |p: &str| digits.len() > 1 && digits[..2].eq_ignore_ascii_case(p);
    if hex {
        integer(2, HEX_RADIX)
    } else if prefixed("0b") {
        integer(2, 2)
    } else if digits.len() > 1 && digits.starts_with('0') && !digits.contains('.') {
        integer(1, OCTAL_RADIX)
    } else {
        digits.parse().ok()
    }
}

fn has_final(owner: &SyntaxNode) -> bool {
    owner
        .children
        .iter()
        .any(|c| matches!(c.kind.as_str(), "modifier" | "variableModifier") && text(c) == "final")
}

fn is_constant(up: &[&SyntaxNode], declaration: usize) -> bool {
    let node = up[declaration];
    match node.kind.as_str() {
        "constantDeclarator" | "enumConstant" => true,
        LOCAL => has_final(node),
        _ => up[..declaration]
            .iter()
            .rev()
            .find(|a| a.kind == LOCAL || a.kind == MEMBER)
            .is_some_and(|o| has_final(o)),
    }
}

fn passes(node: &SyntaxNode) -> bool {
    if WAIVED.contains(&node.kind.as_str()) {
        return true;
    }
    if node.kind != "expression" {
        return false;
    }
    let parts = &node.children;
    parts.len() < 2 || !BLOCKING.contains(&parts[usize::from(parts.len() != 2)].kind.as_str())
}

fn waived(up: &[&SyntaxNode]) -> bool {
    let Some(declaration) = up
        .iter()
        .rposition(|a| DECLARATIONS.contains(&a.kind.as_str()))
    else {
        return false;
    };
    is_constant(up, declaration) && up[declaration + 1..].iter().all(|n| passes(n))
}

fn is_hash_code(node: &SyntaxNode) -> bool {
    let skip = ["typeTypeOrVoid", "formalParameters"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    node.kind == "methodDeclaration"
        && first_descendant(node, "identifier", &skip).is_some_and(|id| text(id) == "hashCode")
}

/// Options of `magic-number`.
pub struct MagicOptions {
    /// Absolute values never reported.
    pub ignored: Vec<f64>,
    /// Ignore numbers in fields.
    pub fields: bool,
    /// Ignore numbers in annotations.
    pub annotations: bool,
    /// Ignore numbers in `hashCode`.
    pub hash_code: bool,
}

/// A numeric literal outside the initializer of a constant.
pub fn magic_number(options: MagicOptions) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| LITERALS.contains(&k))
            .into_iter()
            .filter(|visit| {
                let up = &visit.ancestors;
                let written = text(visit.node);
                let ignored = value(&written).is_some_and(|v| options.ignored.contains(&v.abs()));
                let inside = |kind: &str| up.iter().any(|n| n.kind == kind);
                !ignored
                    && !inside("defaultValue")
                    && !waived(up)
                    && !(options.fields && inside("fieldDeclaration"))
                    && !(options.annotations && inside("annotation"))
                    && !(options.hash_code && up.iter().any(|n| is_hash_code(n)))
            })
            .map(|visit| Hit::with(visit.node.span, text(visit.node)))
            .collect()
    })
}
