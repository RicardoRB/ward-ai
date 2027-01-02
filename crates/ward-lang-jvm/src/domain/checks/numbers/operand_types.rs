//! What the declarations of a file say about the operands of `&`, `|` and `^`: whether an
//! expression is an integer (a bit mask) or a boolean.

use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const DECLARATIONS: [&str; 3] = ["fieldDeclaration", "localVariableDeclaration", "formalParameter"];
const INTEGERS: [&str; 5] = ["int", "long", "short", "byte", "char"];
const ARITHMETIC: [&str; 6] = ["'+'", "'-'", "'*'", "'/'", "'%'", "'~'"];
const COMPARISONS: [&str; 9] = ["'=='", "'!='", "'<='", "'>='", "'instanceof'", "'!'", "'&&'", "'||'", "'>'"];
const BITWISE: [&str; 3] = ["'&'", "'|'", "'^'"];

/// The names a file declares with an integer type and with `boolean`. A name declared as both is in
/// neither set.
pub struct Operands {
    integers: BTreeSet<String>,
    booleans: BTreeSet<String>,
}

impl Operands {
    pub fn of(root: &SyntaxNode) -> Self {
        let mut integers = BTreeSet::new();
        let mut booleans = BTreeSet::new();
        let mut others = BTreeSet::new();
        for declaration in all_descendants(root).into_iter().filter(|n| DECLARATIONS.contains(&n.kind.as_str())) {
            let written = kid(declaration, "typeType").map(text).unwrap_or_default();
            let into = if INTEGERS.contains(&written.as_str()) {
                &mut integers
            } else if written == "boolean" {
                &mut booleans
            } else {
                &mut others
            };
            let names = all_descendants(declaration).into_iter().filter(|n| n.kind == "variableDeclaratorId");
            into.extend(names.map(text));
        }
        let both: BTreeSet<String> = integers.intersection(&booleans).cloned().chain(others).collect();
        integers.retain(|name| !both.contains(name));
        booleans.retain(|name| !both.contains(name));
        Self { integers, booleans }
    }

    /// Whether the expression is shown to be an integer.
    pub fn integer(&self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "integerLiteral" => true,
            "literal" => kid(node, "integerLiteral").is_some() || kid(node, "CHAR_LITERAL").is_some(),
            "identifier" => self.integers.contains(&text(node)),
            "primary" => node.children.iter().any(|c| self.integer(c)),
            "expression" => self.integer_expression(node),
            _ => false,
        }
    }

    fn integer_expression(&self, node: &SyntaxNode) -> bool {
        let has = |kinds: &[&str]| node.children.iter().any(|c| kinds.contains(&c.kind.as_str()));
        if has(&ARITHMETIC) || is_shift(node) {
            return true;
        }
        let passes_on = has(&BITWISE) || kid(node, "primary").is_some();
        passes_on && node.children.iter().any(|c| self.integer(c))
    }

    /// Whether every operand of the bit operators is an integer or is named as a constant.
    pub fn flags(&self, node: &SyntaxNode) -> bool {
        let combines = node.kind == "expression"
            && node.children.iter().any(|c| BITWISE.contains(&c.kind.as_str()));
        if combines {
            let mut operands = node.children.iter().filter(|c| c.kind == "expression");
            return operands.all(|operand| self.flags(operand));
        }
        if let Some(primary) = kid(node, "primary")
            && let Some(grouped) = kid(primary, "expression")
        {
            return self.flags(grouped);
        }
        self.integer(node) || named_constant(&text(node))
    }

    /// Whether the expression is shown to be a boolean.
    pub fn boolean(&self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "literal" => matches!(text(node).as_str(), "true" | "false"),
            "identifier" => self.booleans.contains(&text(node)),
            "primary" => node.children.iter().any(|c| self.boolean(c)),
            "expression" => {
                let has = |kinds: &[&str]| node.children.iter().any(|c| kinds.contains(&c.kind.as_str()));
                let compares = has(&COMPARISONS) || (has(&["'<'"]) && !is_shift(node));
                let passes_on = has(&BITWISE) || kid(node, "primary").is_some();
                (compares && !is_shift(node)) || (passes_on && node.children.iter().any(|c| self.boolean(c)))
            }
            _ => false,
        }
    }
}

/// `<<`, `>>` and `>>>`, which the grammar reads as two or three angle brackets.
fn is_shift(node: &SyntaxNode) -> bool {
    let angles = node.children.iter().filter(|c| matches!(c.kind.as_str(), "'<'" | "'>'")).count();
    angles > 1
}

/// Whether the last part of a written name is in capitals, as `Style.BOLD` is.
fn named_constant(written: &str) -> bool {
    let last = written.rsplit('.').next().unwrap_or_default();
    last.chars().any(|c| c.is_ascii_uppercase())
        && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
