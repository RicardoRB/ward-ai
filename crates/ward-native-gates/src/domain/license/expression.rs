//! An SPDX license expression: terms joined by AND and OR.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseExpression {
    Term { id: String, exception: Option<String> },
    And(Box<LicenseExpression>, Box<LicenseExpression>),
    Or(Box<LicenseExpression>, Box<LicenseExpression>),
}

impl LicenseExpression {
    pub fn term(id: &str) -> LicenseExpression {
        LicenseExpression::Term { id: id.to_owned(), exception: None }
    }

    /// The expression as SPDX writes it; an OR inside an AND gets parentheses.
    pub fn render(&self) -> String {
        match self {
            LicenseExpression::Term { id, exception: None } => id.clone(),
            LicenseExpression::Term { id, exception: Some(exception) } => format!("{id} WITH {exception}"),
            LicenseExpression::And(left, right) => format!("{} AND {}", operand(left), operand(right)),
            LicenseExpression::Or(left, right) => format!("{} OR {}", left.render(), right.render()),
        }
    }

    /// The license ids of the terms, left to right (exceptions are not ids).
    pub fn identifiers(&self) -> Vec<String> {
        match self {
            LicenseExpression::Term { id, .. } => vec![id.clone()],
            LicenseExpression::And(left, right) | LicenseExpression::Or(left, right) => {
                let mut all = left.identifiers();
                all.extend(right.identifiers());
                all
            }
        }
    }
}

fn operand(expression: &LicenseExpression) -> String {
    match expression {
        LicenseExpression::Or(..) => format!("({})", expression.render()),
        _ => expression.render(),
    }
}
