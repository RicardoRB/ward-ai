//! Where record patterns stand, decided on the tokens alone: after `instanceof` or `case`, as a
//! component of a record pattern, and after a `,` that follows a pattern of a `case` label.
//!
//! tree-sitter-java 0.23.5 takes only a simple or a generic name as the type of one (`o instanceof
//! Outer.Some(int n)`, JLS 14.30.1 takes any type) and no `final` on its components, so the parse
//! text has both blanked and the shape pass puts them back.

use std::cell::Cell;

/// The deepest nesting of record patterns that is read.
const MAX_DEPTH: usize = 256;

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
struct Head {
    /// The token indexes of the identifiers and dots of the name.
    name: Vec<usize>,
    /// Whether it has something a record pattern type cannot have: a modifier, an annotation or
    /// array brackets.
    plain: bool,
}

pub(super) struct Scanner<'a> {
    pub(super) text: &'a str,
    pub(super) tokens: &'a [Range],
}

// Where patterns stand.
impl Scanner<'_> {
    /// The qualifiers of every record pattern of the text.
    pub(super) fn qualifiers(&self) -> Vec<Qualifier> {
        (0..self.tokens.len()).flat_map(|at| self.qualifiers_at(at)).collect()
    }

    /// The qualifiers of the patterns that follow token `at`, none when it is neither
    /// `instanceof` nor `case`.
    pub(super) fn qualifiers_at(&self, at: usize) -> Vec<Qualifier> {
        let mut found = Vec::new();
        match self.word(at) {
            "instanceof" => {
                self.pattern(at + 1, 0, &mut found);
            }
            "case" => self.case_patterns(at + 1, &mut found),
            _ => {}
        }
        found
    }

    /// The qualifiers of a `case` label at token `at` whose patterns bind nothing, which the
    /// grammar reads without an error, as method calls.
    pub(super) fn qualifiers_read_as_calls(&self, at: usize) -> Vec<Qualifier> {
        if self.word(at) == "case" && self.calls(at + 1) {
            self.qualifiers_at(at)
        } else {
            Vec::new()
        }
    }

    /// Whether every pattern of the label at token `at` is written as a call is.
    fn calls(&self, mut at: usize) -> bool {
        while let Some(end) = self.call(at, 0) {
            if self.word(end) != "," {
                return true;
            }
            at = end + 1;
        }
        false
    }

    /// The token after the record pattern without a binding at `at`.
    fn call(&self, mut at: usize, depth: usize) -> Option<usize> {
        while self.is_name(at) && self.word(at + 1) == "." {
            at += 2;
        }
        if !self.is_name(at) || self.word(at + 1) != "(" || depth == MAX_DEPTH {
            return None;
        }
        at += 2;
        while self.word(at) != ")" {
            at = if self.word(at) == "_" { at + 1 } else { self.call(at, depth + 1)? };
            match self.word(at) {
                "," => at += 1,
                ")" => {}
                _ => return None,
            }
        }
        Some(at + 1)
    }

    /// The `final`s on the components of the record patterns that follow token `at`, none when it
    /// is neither `instanceof` nor `case`.
    pub(super) fn component_finals_at(&self, at: usize) -> Vec<Range> {
        let mut found = Vec::new();
        if !matches!(self.word(at), "instanceof" | "case") {
            return found;
        }
        let mut next = at + 1;
        while let Some((_, end)) = self.head(next) {
            next = if self.word(end) == "(" {
                let Some(after) = self.closed(end, "(", ")") else { break };
                found.extend((end + 1..after).filter(|&i| self.is_component_final(i)).map(|i| self.tokens[i]));
                after
            } else {
                end + usize::from(self.is_name(end))
            };
            if self.word(next) != "," {
                break;
            }
            next += 1;
        }
        found
    }

    fn is_component_final(&self, at: usize) -> bool {
        self.word(at) == "final" && matches!(self.word(at - 1), "(" | ",")
    }

    pub(super) fn word(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |&(from, to)| &self.text[from..to])
    }

    fn is_name(&self, at: usize) -> bool {
        self.word(at).starts_with(|c: char| is_word(c) && !c.is_ascii_digit())
    }

    fn case_patterns(&self, mut at: usize, found: &mut Vec<Qualifier>) {
        while let Some(end) = self.pattern(at, 0, found) {
            if self.word(end) != "," {
                return;
            }
            at = end + 1;
        }
    }

    /// The token after the pattern at `at`, adding the qualifiers it holds; `None`, adding
    /// nothing, when no pattern stands there.
    fn pattern(&self, at: usize, depth: usize, found: &mut Vec<Qualifier>) -> Option<usize> {
        let (head, end) = self.head(at)?;
        if self.word(end) == "(" {
            if !head.plain || depth == MAX_DEPTH {
                return None;
            }
            let mut inner = Vec::new();
            let after = self.components(end + 1, depth + 1, &mut inner)?;
            found.extend(self.qualifier(&head.name));
            found.append(&mut inner);
            Some(after)
        } else if self.is_name(end) {
            Some(end + 1)
        } else {
            (self.word(at) == "_").then_some(end)
        }
    }

    /// The token after the `)` that closes the components at `at`.
    fn components(&self, mut at: usize, depth: usize, found: &mut Vec<Qualifier>) -> Option<usize> {
        if self.word(at) == ")" {
            return Some(at + 1);
        }
        loop {
            let end = self.pattern(at, depth, found)?;
            match self.word(end) {
                ")" => return Some(end + 1),
                "," => at = end + 1,
                _ => return None,
            }
        }
    }

    fn qualifier(&self, name: &[usize]) -> Option<Qualifier> {
        let (&last, parts) = name.split_last()?;
        (!parts.is_empty()).then(|| Qualifier {
            name: self.tokens[last].0,
            parts: parts.iter().map(|&part| self.tokens[part]).collect(),
            restored: Cell::new(false),
        })
    }
}

// The modifiers and types in them.
impl Scanner<'_> {
    /// The modifiers and type at `at`, and the token after them.
    fn head(&self, at: usize) -> Option<(Head, usize)> {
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
    fn closed(&self, at: usize, open: &str, close: &str) -> Option<usize> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn blanked(text: &str) -> String {
        let tokens = tokens(text);
        let mut blanked = text.to_owned();
        let qualifiers = Scanner { text, tokens: &tokens }.qualifiers();
        for (from, to) in qualifiers.into_iter().flat_map(|q| q.parts) {
            blanked.replace_range(from..to, &" ".repeat(to - from));
        }
        blanked
    }

    fn labels(text: &str, read: impl Fn(&Scanner, usize) -> usize) -> usize {
        let tokens = tokens(text);
        let scanner = Scanner { text, tokens: &tokens };
        (0..tokens.len()).map(|at| read(&scanner, at)).sum()
    }

    #[test]
    fn only_a_case_label_that_binds_nothing_is_read_as_calls() {
        let calls = |text| labels(text, |s, at| s.qualifiers_read_as_calls(at).len());
        for text in ["case a.B() ->", "case a.B(_), c.D() when x ->", "case P(a.B(_)):"] {
            assert!(calls(text) > 0, "{text}");
        }
        for text in ["case a.B(var x) ->", "case a.B(), c.D(int y) ->", "o instanceof a.B()", "case a.B, c ->"] {
            assert_eq!(calls(text), 0, "{text}");
        }
    }

    #[test]
    fn the_finals_of_components_are_those_after_a_parenthesis_or_a_comma() {
        let finals = |text| labels(text, |s, at| s.component_finals_at(at).len());
        assert_eq!(finals("o instanceof A(B(final int s), final C c)"), 2);
        assert_eq!(finals("case a.P(final int x), Q(final var y) ->"), 2);
        assert_eq!(finals("o instanceof final String s && f((final int a) -> a)"), 0);
        assert_eq!(finals("case final String s -> g(final)"), 0);
    }

    #[test]
    fn a_qualifier_is_blanked_only_where_a_record_pattern_stands() {
        assert_eq!(blanked("o instanceof a.B(int x)"), "o instanceof   B(int x)");
        assert_eq!(blanked("case a.B(c.D(var x), e) -> f.g(x);"), "case a.B(c.D(var x), e) -> f.g(x);");
        assert_eq!(blanked("case a.B(c.D(var x), _) -> f.g(x);"), "case   B(  D(var x), _) -> f.g(x);");
        assert_eq!(blanked("case a.B(_), c.D(_) when e.f(1):"), "case   B(_),   D(_) when e.f(1):");
        assert_eq!(blanked("case R(a.B(var x)) when g(x.y(1))"), "case R(  B(var x)) when g(x.y(1))");
        for same in [
            "o instanceof a.B(int)",
            "int a.b(1);",
            "// case a.b(var x)\n\"instanceof a.B(var x)\"",
            "/* instanceof a.B(var x) */ \"\"\"\n case a.B(var x)\n\"\"\"",
            "o instanceof final a.B(var x)",
            "case a.b, c.d -> e.f();",
            "o instanceof a.B b && c.d(e)",
        ] {
            assert_eq!(blanked(same), same);
        }
    }
}
