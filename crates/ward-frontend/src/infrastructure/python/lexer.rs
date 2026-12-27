//! The tokens of Python text, read from the text alone, so an error elsewhere does not change
//! them: names, numbers, whole string literals and operators. Comments, white space and line
//! continuations are left out.

/// The deepest nesting of interpolated strings whose holes are read.
const MAX_HOLES: usize = 16;

/// The length of a quote that is written three times.
const TRIPLE_QUOTE_LENGTH: usize = 3;

/// The prefixes of a string literal, in lower case.
const PREFIXES: [&str; 11] = ["r", "b", "u", "f", "t", "br", "rb", "fr", "rf", "tr", "rt"];

/// The operators of more than one character, the longer ones first.
const OPERATORS: [&str; 24] = [
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "==", "!=", "<=", ">=", "**", "//", "<<", ">>",
    "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=",
];

/// The byte ranges of the tokens of `text`.
pub(super) fn tokens(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some((start, end)) = token(text, at, 0) {
        found.push((start, end));
        at = end;
    }
    found
}

/// The first token from byte `at`, inside `holes` interpolation holes.
fn token(text: &str, mut at: usize, holes: usize) -> Option<(usize, usize)> {
    loop {
        let rest = &text[at..];
        let first = rest.chars().next()?;
        if first == '#' {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if first.is_whitespace() || first == '\\' {
            at += first.len_utf8();
        } else {
            return Some((at, end_of(text, at, first, holes)));
        }
    }
}

/// The end of the token that starts with `first` at byte `at`.
fn end_of(text: &str, at: usize, first: char, holes: usize) -> usize {
    let rest = &text[at..];
    if first == '"' || first == '\'' {
        return literal_end(text, at, false, holes);
    }
    if first.is_ascii_digit() {
        return at + number_len(rest);
    }
    if is_name(first) {
        let end = at + rest.find(|c| !is_name(c)).unwrap_or(rest.len());
        let prefix = text[at..end].to_ascii_lowercase();
        let quoted = text[end..].starts_with(['"', '\'']) && PREFIXES.contains(&prefix.as_str());
        let interpolated = prefix.contains(['f', 't']);
        return if quoted { literal_end(text, end, interpolated, holes) } else { end };
    }
    at + OPERATORS.iter().find(|operator| rest.starts_with(*operator)).map_or(first.len_utf8(), |o| o.len())
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace())
}

/// The length of a number: digits, letters, dots and the sign of an exponent.
fn number_len(rest: &str) -> usize {
    let decimal = !rest.starts_with("0x") && !rest.starts_with("0X");
    let mut previous = ' ';
    rest.find(|c: char| {
        let signed = decimal && matches!(c, '+' | '-') && matches!(previous, 'e' | 'E');
        previous = c;
        !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || signed)
    })
    .unwrap_or(rest.len())
}

/// The literal that a quote opens at byte `at`.
struct Literal<'a> {
    text: &'a str,
    quote: &'a str,
    interpolated: bool,
    holes: usize,
}

/// The end of the literal whose quote is at byte `at`.
fn literal_end(text: &str, at: usize, interpolated: bool, holes: usize) -> usize {
    let one = &text[at..at + 1];
    let triple = text[at + 1..].starts_with(one) && text[at + 2..].starts_with(one);
    let quote = &text[at..at + if triple { TRIPLE_QUOTE_LENGTH } else { 1 }];
    let literal = Literal { text, quote, interpolated: interpolated && holes < MAX_HOLES, holes };
    literal.end(at + quote.len())
}

impl Literal<'_> {
    /// The end of the literal whose body starts at byte `at`. One with single quotes also ends
    /// before a line break, so a quote that is not closed hides no more than its line.
    fn end(&self, mut at: usize) -> usize {
        while let Some(c) = self.text[at..].chars().next() {
            let rest = &self.text[at..];
            if rest.starts_with(self.quote) {
                return at + self.quote.len();
            }
            if c == '\n' && self.quote.len() == 1 {
                return at;
            }
            at += match c {
                '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                '{' | '}' if self.interpolated && rest[1..].starts_with(c) => 2,
                '{' if self.interpolated => self.hole_end(at + 1) - at,
                _ => c.len_utf8(),
            };
        }
        at
    }

    /// The end of the interpolation hole that starts at byte `at`: its expression, read as
    /// tokens, and its format, read as text.
    fn hole_end(&self, mut at: usize) -> usize {
        let mut depth = 0_usize;
        while let Some((start, end)) = token(self.text, at, self.holes + 1) {
            at = end;
            match &self.text[start..end] {
                "(" | "[" | "{" => depth += 1,
                "}" if depth == 0 => return end,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                ":" if depth == 0 => return self.format_end(end),
                _ => {}
            }
        }
        self.text.len()
    }

    /// The end of the format of a hole, which can hold holes of its own.
    fn format_end(&self, mut at: usize) -> usize {
        while let Some(c) = self.text[at..].chars().next() {
            if self.text[at..].starts_with(self.quote) {
                return at;
            }
            match c {
                '}' => return at + 1,
                '{' if self.holes + 1 < MAX_HOLES => {
                    let inner = Literal { holes: self.holes + 1, ..*self };
                    at = inner.hole_end(at + 1);
                }
                _ => at += c.len_utf8(),
            }
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<&str> {
        tokens(text).into_iter().map(|(start, end)| &text[start..end]).collect()
    }

    #[test]
    fn literals_of_every_kind_are_one_token_and_comments_none() {
        let text = "a = 'x\\'[' rb\"\"\"\n# [\n\"\"\" # class B[T = 1]\n\\\n**b != 1.5e-3";
        let expected = ["a", "=", "'x\\'['", "rb\"\"\"\n# [\n\"\"\"", "**", "b", "!=", "1.5e-3"];
        assert_eq!(words(text), expected);
    }

    #[test]
    fn the_holes_of_an_interpolated_string_can_hold_its_quote() {
        for literal in ["f\"{a[\"k\"]}\"", "f'{x!r:>{width}} {{'", "f\"{f\"{a}\"}\"", "f'{ {'}': 1} }'"] {
            assert_eq!(words(&format!("{literal} x")), [literal, "x"], "{literal}");
        }
    }

    #[test]
    fn a_quote_that_is_not_closed_hides_no_more_than_its_line() {
        assert_eq!(words("'ab\nclass"), ["'ab", "class"]);
    }
}
