//! The tokens of C# text, read from the text alone, so an error elsewhere does not change them:
//! names, numbers, literals and operators. Comments and white space are left out. An interpolated
//! string is its text in pieces and the tokens of its holes.

/// The deepest nesting of interpolated strings whose holes are read.
const MAX_HOLES: usize = 16;

/// The quotes that open a raw string literal.
const RAW_QUOTES: &str = "\"\"\"";

/// The operators of more than one character, the longer ones first.
const OPERATORS: [&str; 29] = [
    ">>>=", "??=", ">>>", "<<=", ">>=", "...", "::", "=>", "??", "?.", "==", "!=", "<=", ">=", "&&",
    "||", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", ">>", "<<", "->",
];

/// The tokens of one text.
pub(super) struct Tokens {
    text: String,
    spans: Vec<(usize, usize)>,
}

impl Tokens {
    pub(super) fn of(text: &str) -> Self {
        let mut reader = Reader { text, at: 0, spans: Vec::new() };
        while reader.next_start().is_some() {
            reader.token(0);
        }
        Self { text: text.to_owned(), spans: reader.spans }
    }

    pub(super) fn count(&self) -> usize {
        self.spans.len()
    }

    /// The text of the whole file.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// The bytes of token `index`.
    pub(super) fn span(&self, index: usize) -> (usize, usize) {
        self.spans[index]
    }

    /// The text of token `index`, empty past the end.
    pub(super) fn at(&self, index: usize) -> &str {
        self.spans.get(index).map_or("", |&(start, end)| &self.text[start..end])
    }
}

/// How the literal that is being read ends and where its holes are.
#[derive(Clone, Copy)]
struct Literal {
    /// How many quotes close it.
    quotes: usize,
    /// How many braces open a hole; none for a literal that is not interpolated.
    braces: usize,
    /// Whether `\` escapes the next character; such a literal also ends before a line break.
    escapes: bool,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    spans: Vec<(usize, usize)>,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Moves past white space and comments; the byte of the next token.
    fn next_start(&mut self) -> Option<usize> {
        loop {
            let rest = self.rest();
            let skipped = if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if let Some(comment) = rest.strip_prefix("/*") {
                comment.find("*/").map_or(rest.len(), |end| end + "/**/".len())
            } else {
                rest.len() - rest.trim_start().len()
            };
            if skipped == 0 {
                return (!rest.is_empty()).then_some(self.at);
            }
            self.at += skipped;
        }
    }

    /// Reads the token at the cursor, inside `holes` interpolation holes.
    fn token(&mut self, holes: usize) {
        let start = self.at;
        let rest = self.rest();
        let prefix = rest.len() - rest.trim_start_matches(['$', '@']).len();
        if rest[prefix..].starts_with('"') {
            return self.string(prefix, holes);
        }
        let first = rest.chars().next().unwrap_or_default();
        self.at += match first {
            '\'' => char_len(rest),
            '@' => 1 + word_len(&rest[1..]),
            c if c.is_ascii_digit() => number_len(rest),
            c if is_word(c) => word_len(rest),
            c => OPERATORS.iter().find(|operator| rest.starts_with(*operator)).map_or(c.len_utf8(), |o| o.len()),
        };
        self.spans.push((start, self.at));
    }

    /// Reads the string literal whose `$` and `@` take `prefix` bytes at the cursor.
    fn string(&mut self, prefix: usize, holes: usize) {
        let rest = self.rest();
        let dollars = rest[..prefix].matches('$').count();
        let verbatim = rest[..prefix].contains('@');
        let raw = !verbatim && rest[prefix..].starts_with(RAW_QUOTES);
        let quotes = if raw { rest.len() - prefix - rest[prefix..].trim_start_matches('"').len() } else { 1 };
        let braces = if holes < MAX_HOLES { dollars } else { 0 };
        let literal = Literal { quotes, braces, escapes: !verbatim && !raw };
        let start = self.at;
        self.at += prefix + quotes;
        self.body(start, literal, holes);
    }

    /// Reads the body of a literal whose current piece starts at `start`.
    fn body(&mut self, mut start: usize, literal: Literal, holes: usize) {
        while let Some(c) = self.rest().chars().next() {
            let rest = self.rest();
            let run = rest.len() - rest.trim_start_matches(c).len();
            if c == '"' && literal.quotes == 1 && !literal.escapes && run > 1 {
                self.at += 2;
            } else if c == '"' && run >= literal.quotes {
                self.at += literal.quotes;
                break;
            } else if c == '\n' && literal.escapes {
                break;
            } else if c == '{' && literal.braces > 0 && opens_hole(run, literal) {
                self.at += run;
                self.spans.push((start, self.at));
                self.hole(holes);
                start = self.at;
            } else if c == '\\' && literal.escapes {
                self.at += 1;
                self.at += self.rest().chars().next().map_or(0, char::len_utf8);
            } else {
                self.at += if c == '{' || c == '"' { run } else { c.len_utf8() };
            }
        }
        self.spans.push((start, self.at));
    }

    /// Reads the tokens of a hole and passes its format, up to the brace that closes it.
    fn hole(&mut self, holes: usize) {
        let mut depth = 0_usize;
        while let Some(start) = self.next_start() {
            match self.rest().chars().next() {
                Some('}') if depth == 0 => return,
                Some(':') if depth == 0 && !self.rest().starts_with("::") => {
                    let end = self.rest().find(['}', '"']).unwrap_or(self.rest().len());
                    self.at += end;
                    return;
                }
                _ => {}
            }
            self.token(holes + 1);
            match &self.text[start..self.at] {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
}

/// Whether a run of `{` opens a hole: doubled braces are text, but in a raw literal, where the
/// count of `$` says how many open one.
fn opens_hole(run: usize, literal: Literal) -> bool {
    if literal.quotes > 1 { run >= literal.braces } else { run % 2 == 1 }
}

/// The length of the character literal at the start of `rest`, which ends before a line break.
fn char_len(rest: &str) -> usize {
    let mut chars = rest.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\'' => return at + 1,
            '\n' => return at,
            _ => {}
        }
    }
    rest.len()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace())
}

fn word_len(rest: &str) -> usize {
    rest.find(|c| !is_word(c)).unwrap_or(rest.len())
}

/// The length of a number: a word, and the digits after a `.`.
fn number_len(rest: &str) -> usize {
    let whole = word_len(rest);
    match rest[whole..].strip_prefix('.') {
        Some(fraction) if fraction.starts_with(|c: char| c.is_ascii_digit()) => whole + 1 + word_len(fraction),
        _ => whole,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        let tokens = Tokens::of(text);
        (0..tokens.count()).map(|i| tokens.at(i).to_owned()).collect()
    }

    #[test]
    fn literals_are_one_token_and_comments_none() {
        let text = "a = '\\'' + @\"x\"\"\n y\" /* union */ + \"\\\"z\" // union\n + \"\"\"\n union \"\" \"\"\" + @if >>= 1.5;";
        let expected = ["a", "=", "'\\''", "+", "@\"x\"\"\n y\"", "+", "\"\\\"z\"", "+", "\"\"\"\n union \"\" \"\"\"", "+", "@if", ">>=", "1.5", ";"];
        assert_eq!(words(text), expected);
    }

    #[test]
    fn the_holes_of_an_interpolated_string_are_read_as_tokens() {
        assert_eq!(words("$\"{{a}} {b[\"}\"],5:#}\" c"), ["$\"{{a}} {", "b", "[", "\"}\"", "]", ",", "5", "}\"", "c"]);
        assert_eq!(words("$$\"\"\"{a} {{b}}\"\"\" c"), ["$$\"\"\"{a} {{", "b", "}}\"\"\"", "c"]);
    }
}
