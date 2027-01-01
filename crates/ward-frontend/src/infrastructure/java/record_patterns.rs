//! Where record patterns stand, decided on the tokens alone: after `instanceof` or `case`, as a
//! component of a record pattern, and after a `,` that follows a pattern of a `case` label.

use super::record_types::{Qualifier, Range, Scanner};
use std::cell::Cell;

/// The deepest nesting of record patterns that is read.
const MAX_DEPTH: usize = 256;

/// The record patterns of the tokens, read for the qualifiers of their types.
pub(super) struct RecordPatterns<'a>(pub(super) Scanner<'a>);

impl RecordPatterns<'_> {
    /// The qualifiers of every record pattern of the text.
    pub(super) fn qualifiers(&self) -> Vec<Qualifier> {
        (0..self.0.tokens.len()).flat_map(|at| self.qualifiers_at(at)).collect()
    }

    /// The qualifiers of the patterns that follow token `at`, none when it is neither
    /// `instanceof` nor `case`.
    pub(super) fn qualifiers_at(&self, at: usize) -> Vec<Qualifier> {
        let mut found = Vec::new();
        match self.0.word(at) {
            "instanceof" => {
                self.pattern(at + 1, 0, &mut found);
            }
            "case" => self.case_patterns(at + 1, &mut found),
            _ => {}
        }
        found
    }

    fn case_patterns(&self, mut at: usize, found: &mut Vec<Qualifier>) {
        while let Some(end) = self.pattern(at, 0, found) {
            if self.0.word(end) != "," {
                return;
            }
            at = end + 1;
        }
    }

    /// The token after the pattern at `at`, adding the qualifiers it holds; `None`, adding
    /// nothing, when no pattern stands there.
    fn pattern(&self, at: usize, depth: usize, found: &mut Vec<Qualifier>) -> Option<usize> {
        let (head, end) = self.0.head(at)?;
        if self.0.word(end) == "(" {
            if !head.plain || depth == MAX_DEPTH {
                return None;
            }
            let mut inner = Vec::new();
            let after = self.components(end + 1, depth + 1, &mut inner)?;
            found.extend(self.qualifier(&head.name));
            found.append(&mut inner);
            Some(after)
        } else if self.0.is_name(end) {
            Some(end + 1)
        } else {
            (self.0.word(at) == "_").then_some(end)
        }
    }

    /// The token after the `)` that closes the components at `at`.
    fn components(&self, mut at: usize, depth: usize, found: &mut Vec<Qualifier>) -> Option<usize> {
        if self.0.word(at) == ")" {
            return Some(at + 1);
        }
        loop {
            let end = self.pattern(at, depth, found)?;
            match self.0.word(end) {
                ")" => return Some(end + 1),
                "," => at = end + 1,
                _ => return None,
            }
        }
    }

    fn qualifier(&self, name: &[usize]) -> Option<Qualifier> {
        let (&last, parts) = name.split_last()?;
        (!parts.is_empty()).then(|| Qualifier {
            name: self.0.tokens[last].0,
            parts: parts.iter().map(|&part| self.0.tokens[part]).collect(),
            restored: Cell::new(false),
        })
    }
}

/// The `case` labels whose patterns are all written as calls are.
pub(super) struct CallPatterns<'a>(pub(super) Scanner<'a>);

impl CallPatterns<'_> {
    /// The qualifiers of a `case` label at token `at` whose patterns bind nothing, which the
    /// grammar reads without an error, as method calls.
    pub(super) fn qualifiers_read_as_calls(&self, at: usize) -> Vec<Qualifier> {
        if self.0.word(at) == "case" && self.calls(at + 1) {
            RecordPatterns(self.0).qualifiers_at(at)
        } else {
            Vec::new()
        }
    }

    /// Whether every pattern of the label at token `at` is written as a call is.
    fn calls(&self, mut at: usize) -> bool {
        while let Some(end) = self.call(at, 0) {
            if self.0.word(end) != "," {
                return true;
            }
            at = end + 1;
        }
        false
    }

    /// The token after the record pattern without a binding at `at`.
    fn call(&self, mut at: usize, depth: usize) -> Option<usize> {
        while self.0.is_name(at) && self.0.word(at + 1) == "." {
            at += 2;
        }
        if !self.0.is_name(at) || self.0.word(at + 1) != "(" || depth == MAX_DEPTH {
            return None;
        }
        at += 2;
        while self.0.word(at) != ")" {
            at = if self.0.word(at) == "_" { at + 1 } else { self.call(at, depth + 1)? };
            match self.0.word(at) {
                "," => at += 1,
                ")" => {}
                _ => return None,
            }
        }
        Some(at + 1)
    }
}

/// The `final`s on the components of record patterns.
pub(super) struct ComponentFinals<'a>(pub(super) Scanner<'a>);

impl ComponentFinals<'_> {
    /// The `final`s on the components of the record patterns that follow token `at`, none when it
    /// is neither `instanceof` nor `case`.
    pub(super) fn at(&self, at: usize) -> Vec<Range> {
        let mut found = Vec::new();
        if !matches!(self.0.word(at), "instanceof" | "case") {
            return found;
        }
        let mut next = at + 1;
        while let Some((_, end)) = self.0.head(next) {
            next = if self.0.word(end) == "(" {
                let Some(after) = self.0.closed(end, "(", ")") else { break };
                found.extend((end + 1..after).filter(|&i| self.is_component_final(i)).map(|i| self.0.tokens[i]));
                after
            } else {
                end + usize::from(self.0.is_name(end))
            };
            if self.0.word(next) != "," {
                break;
            }
            next += 1;
        }
        found
    }

    fn is_component_final(&self, at: usize) -> bool {
        self.0.word(at) == "final" && matches!(self.0.word(at - 1), "(" | ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::java::record_types::tokens;

    fn blanked(text: &str) -> String {
        let tokens = tokens(text);
        let mut blanked = text.to_owned();
        let qualifiers = RecordPatterns(Scanner { text, tokens: &tokens }).qualifiers();
        for (from, to) in qualifiers.into_iter().flat_map(|q| q.parts) {
            blanked.replace_range(from..to, &" ".repeat(to - from));
        }
        blanked
    }

    fn labels(text: &str, read: impl Fn(Scanner, usize) -> usize) -> usize {
        let tokens = tokens(text);
        let scanner = Scanner { text, tokens: &tokens };
        (0..tokens.len()).map(|at| read(scanner, at)).sum()
    }

    #[test]
    fn only_a_case_label_that_binds_nothing_is_read_as_calls() {
        let calls = |text| labels(text, |s, at| CallPatterns(s).qualifiers_read_as_calls(at).len());
        for text in ["case a.B() ->", "case a.B(_), c.D() when x ->", "case P(a.B(_)):"] {
            assert!(calls(text) > 0, "{text}");
        }
        for text in ["case a.B(var x) ->", "case a.B(), c.D(int y) ->", "o instanceof a.B()", "case a.B, c ->"] {
            assert_eq!(calls(text), 0, "{text}");
        }
    }

    #[test]
    fn the_finals_of_components_are_those_after_a_parenthesis_or_a_comma() {
        let finals = |text| labels(text, |s, at| ComponentFinals(s).at(at).len());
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
