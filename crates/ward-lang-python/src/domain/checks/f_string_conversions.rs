//! Conversions to text inside the replacement fields of an f-string.
use super::support::Hit;
use crate::domain::fstring;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The expression of each replacement field of an f-string token, with whether the field has a
/// conversion.
fn fields(token: &[char]) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < token.len() {
        if token[index] == '{' && token.get(index + 1) == Some(&'{') {
            index += 2;
        } else if token[index] == '{' {
            let (field, next) = one_field(token, index + 1);
            found.push(field);
            index = next;
        } else {
            index += 1;
        }
    }
    found
}

/// What the scan of one replacement field has seen so far.
struct FieldScan {
    depth: i32,
    expression_end: Option<usize>,
    converted: bool,
}

impl FieldScan {
    fn read(&mut self, token: &[char], index: usize) {
        let current = token[index];
        match current {
            '{' | '(' | '[' => self.depth += 1,
            '}' | ')' | ']' => self.depth -= 1,
            '!' | ':' if self.depth == 1 && self.expression_end.is_none() && token.get(index + 1) != Some(&'=') => {
                self.expression_end = Some(index);
                self.converted = current == '!';
            }
            _ => {}
        }
    }
}

fn one_field(token: &[char], start: usize) -> ((String, bool), usize) {
    let mut scan = FieldScan { depth: 1, expression_end: None, converted: false };
    let mut index = start;
    while index < token.len() && scan.depth > 0 {
        if fstring::is_quote(&token[index]) {
            index = fstring::skip_string(token, index);
            continue;
        }
        scan.read(token, index);
        index += 1;
    }
    let end = scan.expression_end.unwrap_or_else(|| index.saturating_sub(1)).max(start);
    ((token[start..end.min(token.len())].iter().collect(), scan.converted), index)
}

/// Whether `expression` is one call of `str`, `repr` or `ascii` with one argument.
fn is_conversion_call(expression: &str) -> bool {
    let trimmed = expression.trim();
    let Some(open) = trimmed.find('(') else { return false };
    let balanced = trimmed.ends_with(')') && {
        let mut depth = 0_i32;
        let mut closes_last = true;
        for (at, c) in trimmed.char_indices().skip(open) {
            depth += i32::from(c == '(') - i32::from(c == ')');
            if depth == 0 && at + 1 < trimmed.len() {
                closes_last = false;
            }
        }
        closes_last
    };
    balanced && ["str", "repr", "ascii"].contains(&&trimmed[..open]) && !trimmed[open + 1..trimmed.len() - 1].contains(',')
}

/// An f-string field that calls `str`, `repr` or `ascii` where a conversion flag does the same.
#[must_use]
pub fn explicit_f_string_type_conversion(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    leaves(root)
        .into_iter()
        .filter(|leaf| leaf.kind == "STRING")
        .filter(|leaf| {
            let token = text(leaf);
            fstring::is_f_string(&token)
                && fields(&token.chars().collect::<Vec<_>>()).iter().any(|(expression, converted)| !converted && is_conversion_call(expression))
        })
        .map(|leaf| Hit::at(leaf.span))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::fields;

    fn of(token: &str) -> Vec<(String, bool)> {
        fields(&token.chars().collect::<Vec<_>>())
    }

    #[test]
    fn a_conversion_or_a_format_spec_ends_the_expression_of_a_field() {
        assert_eq!(of("f\"{x!r}\""), [("x".to_owned(), true)]);
        assert_eq!(of("f\"{x:>10}\""), [("x".to_owned(), false)]);
        assert_eq!(of("f\"{x!r:{w}}\""), [("x".to_owned(), true)]);
    }

    #[test]
    fn a_colon_inside_brackets_and_a_not_equal_operator_stay_in_the_expression() {
        assert_eq!(of("f\"{a[1:2]}\""), [("a[1:2]".to_owned(), false)]);
        assert_eq!(of("f\"{x != y}\""), [("x != y".to_owned(), false)]);
        assert_eq!(of("f\"{x!=y!s}\""), [("x!=y".to_owned(), true)]);
    }

    #[test]
    fn doubled_braces_are_text_and_every_field_is_read() {
        assert_eq!(of("f\"{{a}} {b} {c!a}\""), [("b".to_owned(), false), ("c".to_owned(), true)]);
    }
}
