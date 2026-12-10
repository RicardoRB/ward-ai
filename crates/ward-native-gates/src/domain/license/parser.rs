//! Parses the text of a license name as an SPDX expression: `OR` binds loosest, then `AND`, then
//! `WITH`. Anything that is not an expression gives `None`.

use super::LicenseExpression;

/// `[A-Za-z0-9][A-Za-z0-9.:_-]*\+?`
fn is_identifier(token: &str) -> bool {
    let body = token.strip_suffix('+').unwrap_or(token);
    let mut chars = body.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphanumeric()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '_' | '-'))
}

/// Java's `\s`: ASCII whitespace only.
fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    for character in text.trim_matches(is_space).chars() {
        if is_space(character) || character == '(' || character == ')' {
            if !word.is_empty() {
                tokens.push(std::mem::take(&mut word));
            }
            if !is_space(character) {
                tokens.push(character.to_string());
            }
        } else {
            word.push(character);
        }
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    tokens
}

struct Parser {
    tokens: Vec<String>,
    position: usize,
}

pub fn parse_expression(text: &str) -> Option<LicenseExpression> {
    let tokens = tokens(text);
    if tokens.is_empty() {
        return None;
    }
    let mut parser = Parser { tokens, position: 0 };
    let expression = parser.or()?;
    (parser.position == parser.tokens.len()).then_some(expression)
}

impl Parser {
    fn or(&mut self) -> Option<LicenseExpression> {
        let left = self.and()?;
        if !self.peek_is("OR") {
            return Some(left);
        }
        self.position += 1;
        let right = self.or()?;
        Some(LicenseExpression::Or(Box::new(left), Box::new(right)))
    }

    fn and(&mut self) -> Option<LicenseExpression> {
        let left = self.with()?;
        if !self.peek_is("AND") {
            return Some(left);
        }
        self.position += 1;
        let right = self.and()?;
        Some(LicenseExpression::And(Box::new(left), Box::new(right)))
    }

    fn with(&mut self) -> Option<LicenseExpression> {
        let primary = self.primary()?;
        match primary {
            LicenseExpression::Term { id, .. } if self.peek_is("WITH") => {
                self.position += 1;
                self.identifier().map(|exception| LicenseExpression::Term { id, exception: Some(exception) })
            }
            other => Some(other),
        }
    }

    fn primary(&mut self) -> Option<LicenseExpression> {
        if self.tokens.get(self.position).is_some_and(|token| token == "(") {
            self.position += 1;
            let inner = self.or()?;
            if self.tokens.get(self.position).is_none_or(|token| token != ")") {
                return None;
            }
            self.position += 1;
            return Some(inner);
        }
        self.identifier().map(|id| LicenseExpression::Term { id, exception: None })
    }

    fn identifier(&mut self) -> Option<String> {
        let token = self.tokens.get(self.position)?;
        if !is_identifier(token) || is_operator(token) {
            return None;
        }
        self.position += 1;
        Some(token.clone())
    }

    fn peek_is(&self, operator: &str) -> bool {
        self.tokens.get(self.position).is_some_and(|token| token.eq_ignore_ascii_case(operator))
    }
}

fn is_operator(token: &str) -> bool {
    ["AND", "OR", "WITH"].iter().any(|operator| token.eq_ignore_ascii_case(operator))
}
