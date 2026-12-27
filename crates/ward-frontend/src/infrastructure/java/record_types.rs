//! The tokens that record patterns are read from, and what is read of one.
//!
//! tree-sitter-java 0.23.5 takes only a simple or a generic name as the type of one (`o instanceof
//! Outer.Some(int n)`, JLS 14.30.1 takes any type) and no `final` on its components, so the parse
//! text has both blanked and the shape pass puts them back.

use std::cell::Cell;

/// The byte range of one identifier or `.` of a qualifier.
pub(super) type Range = (usize, usize);

/// The blanked qualifier of one record pattern type.
pub(super) struct Qualifier {
    /// The byte where the simple name that stays starts.
    pub(super) name: usize,
    /// Its identifiers and dots in source order, the dot before the simple name last.
    pub(super) parts: Vec<Range>,
    /// Whether the shape pass put it back.
    pub(super) restored: Cell<bool>,
}

/// The byte ranges of the tokens: identifiers, literals and single punctuation characters.
/// Comments and white space are left out.
pub(super) fn tokens(text: &str) -> Vec<Range> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if let Some(comment) = rest.strip_prefix("/*") {
            at += comment.find("*/").map_or(rest.len(), |end| end + "/**/".len());
        } else if first.is_whitespace() {
            at += first.len_utf8();
        } else {
            let len = token_len(rest, first);
            found.push((at, at + len));
            at += len;
        }
    }
    found
}

fn token_len(rest: &str, first: char) -> usize {
    if rest.starts_with("\"\"\"") {
        literal_len(rest, "\"\"\"")
    } else if first == '"' {
        literal_len(rest, "\"")
    } else if first == '\'' {
        literal_len(rest, "'")
    } else if is_word(first) {
        rest.find(|c| !is_word(c)).unwrap_or(rest.len())
    } else {
        first.len_utf8()
    }
}

/// The length of the literal that `quote` opens at the start of `rest`.
fn literal_len(rest: &str, quote: &str) -> usize {
    let mut chars = rest.char_indices().skip(quote.len());
    while let Some((at, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if rest[at..].starts_with(quote) {
            return at + quote.len();
        }
    }
    rest.len()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

/// What stands before a `(` or a binding name: a type with its modifiers.
pub(super) struct Head {
    /// The token indexes of the identifiers and dots of the name.
    pub(super) name: Vec<usize>,
    /// Whether it has something a record pattern type cannot have: a modifier, an annotation or
    /// array brackets.
    pub(super) plain: bool,
}

/// The tokens of a text, read one at a time: words, names, and the modifiers and types made of
/// them. The readers of patterns are built over it.
#[derive(Clone, Copy)]
pub(super) struct Scanner<'a> {
    pub(super) text: &'a str,
    pub(super) tokens: &'a [Range],
}

impl Scanner<'_> {
    pub(super) fn word(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |&(from, to)| &self.text[from..to])
    }

    pub(super) fn is_name(&self, at: usize) -> bool {
        self.word(at).starts_with(|c: char| is_word(c) && !c.is_ascii_digit())
    }

    /// The modifiers and type at `at`, and the token after them.
    pub(super) fn head(&self, at: usize) -> Option<(Head, usize)> {
        let start = self.modifiers(at)?;
        let mut head = Head { name: Vec::new(), plain: start == at };
        let mut end = start;
        loop {
            if !self.is_name(end) {
                return None;
            }
            head.name.push(end);
            end = self.type_arguments(end + 1)?;
            if self.word(end) != "." {
                break;
            }
            head.name.push(end);
            let next = self.modifiers(end + 1)?;
            head.plain &= next == end + 1;
            end = next;
        }
        let dims = self.dims(end)?;
        head.plain &= dims == end;
        Some((head, dims))
    }

    /// The token after the `final`s and annotations at `at`.
    fn modifiers(&self, mut at: usize) -> Option<usize> {
        loop {
            match self.word(at) {
                "final" => at += 1,
                "@" => at = self.annotation(at + 1)?,
                _ => return Some(at),
            }
        }
    }

    /// The token after the annotation name at `at` and its arguments.
    fn annotation(&self, mut at: usize) -> Option<usize> {
        while self.word(at + 1) == "." {
            at += 2;
        }
        if self.word(at + 1) == "(" {
            self.closed(at + 1, "(", ")")
        } else {
            Some(at + 1)
        }
    }

    fn type_arguments(&self, at: usize) -> Option<usize> {
        if self.word(at) == "<" {
            self.closed(at, "<", ">")
        } else {
            Some(at)
        }
    }

    fn dims(&self, mut at: usize) -> Option<usize> {
        loop {
            let open = self.modifiers(at)?;
            if self.word(open) != "[" || self.word(open + 1) != "]" {
                return Some(at);
            }
            at = open + 2;
        }
    }

    /// The token after the `close` that matches the `open` at `at`. A `;` or `{` ends the search
    /// outside an annotation argument, so an unmatched `<` stops early.
    pub(super) fn closed(&self, at: usize, open: &str, close: &str) -> Option<usize> {
        let mut depth = 0_usize;
        for end in at..self.tokens.len() {
            let word = self.word(end);
            if word == open {
                depth += 1;
            } else if word == close {
                depth -= 1;
                if depth == 0 {
                    return Some(end + 1);
                }
            } else if open == "<" && matches!(word, ";" | "{" | ")") {
                return None;
            }
        }
        None
    }
}
