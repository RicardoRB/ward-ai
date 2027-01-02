//! `new BigDecimal(literal)` where the double does not hold the value the literal writes.

use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// More than the number of fraction digits any double has.
const EXACT_DIGITS: usize = 1100;

/// Whether a `double` holds exactly the value that the decimal literal writes. A literal that is
/// not of the form `1.5`, such as one with an exponent, is not judged.
fn inexact(literal: &str) -> bool {
    let written = literal.trim_end_matches(['d', 'D']).replace('_', "");
    let Some((whole, fraction)) = written.split_once('.') else {
        return false;
    };
    if !whole.chars().chain(fraction.chars()).all(|c| c.is_ascii_digit()) {
        return false;
    }
    written.parse::<f64>().is_ok_and(|value| {
        let exact = format!("{value:.EXACT_DIGITS$}");
        let (digits, decimals) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
        digits.trim_start_matches('0') != whole.trim_start_matches('0')
            || decimals.trim_end_matches('0') != fraction.trim_end_matches('0')
    })
}

/// The one argument of `new BigDecimal(...)`.
fn argument(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let creator = kid(expression, "creator")?;
    let name: String = text(kid(creator, "createdName")?);
    if !matches!(name.as_str(), "BigDecimal" | "java.math.BigDecimal") {
        return None;
    }
    let list = kid(kid(kid(creator, "classCreatorRest")?, "arguments")?, "expressionList")?;
    match kids(list, "expression").as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

pub fn inexact_decimal_argument() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|v| {
                argument(v.node).is_some_and(|given| {
                    let written = text(given);
                    inexact(written.strip_prefix('-').unwrap_or(&written))
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
