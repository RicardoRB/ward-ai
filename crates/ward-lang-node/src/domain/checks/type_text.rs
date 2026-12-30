//! Reading the text of a printed or written type.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

/// The text of a written type, with a space only between two words.
pub(super) fn written_text(ty: &SyntaxNode) -> String {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut end = 0;
    leaves(ty).iter().fold(String::new(), |mut text, leaf| {
        let next = leaf_text(leaf);
        // leaves that touch in the source are one word, as the characters of a template literal
        if leaf.span.start_offset() > end && text.ends_with(word) && next.starts_with(word) {
            text.push(' ');
        }
        end = leaf.span.end_offset();
        text.push_str(next);
        text
    })
}

/// The members of a type text split at `separator` outside brackets, braces, parentheses and
/// string literals. The `>` of `=>` closes no bracket, and a function type at the top level takes
/// the unions and intersections that follow its arrow, as its return type.
pub(super) fn split_outer(name: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut scan = Scan::default();
    let mut start = 0;
    for (at, c) in name.char_indices() {
        let takes_rest = scan.arrow && matches!(separator, '|' | '&');
        if scan.read(c) && c == separator && !takes_rest {
            parts.push(name[start..at].trim());
            start = at + c.len_utf8();
        }
    }
    parts.push(name[start..].trim());
    parts
}

/// Whether the text is a function type: it has an arrow outside every bracket.
pub(super) fn is_function_type(name: &str) -> bool {
    let mut scan = Scan::default();
    name.chars().for_each(|c| {
        scan.read(c);
    });
    scan.arrow
}

/// A function type split at its arrow: what stands before it, the parameters and what may precede
/// them, and the return type after it. None when the text is no function type.
pub(super) fn split_arrow(name: &str) -> Option<(&str, &str)> {
    let mut scan = Scan::default();
    name.char_indices().find_map(|(at, c)| {
        scan.read(c);
        scan.arrow.then(|| (name[..at - 1].trim(), name[at + 1..].trim()))
    })
}

/// What has been read of a type text.
#[derive(Default)]
struct Scan {
    depth: i32,
    quote: Option<char>,
    escaped: bool,
    previous: char,
    /// An arrow was read outside every bracket.
    arrow: bool,
}

impl Scan {
    /// Reads `c`; whether it stands outside every bracket and string.
    fn read(&mut self, c: char) -> bool {
        let previous = std::mem::replace(&mut self.previous, c);
        if let Some(open) = self.quote {
            self.close_quote(open, c);
            return false;
        }
        match c {
            '"' | '\'' | '`' => self.quote = Some(c),
            '<' | '(' | '{' | '[' => self.depth += 1,
            '>' if previous == '=' => self.arrow |= self.depth == 0,
            '>' | ')' | '}' | ']' => self.depth -= 1,
            _ => return self.depth == 0,
        }
        false
    }

    fn close_quote(&mut self, open: char, c: char) {
        if self.escaped {
            self.escaped = false;
        } else if c == '\\' {
            self.escaped = true;
        } else if c == open {
            self.quote = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_union_splits_outside_brackets_and_strings() {
        assert_eq!(split_outer("Promise<A | B> | null", '|'), ["Promise<A | B>", "null"]);
        assert_eq!(split_outer("\"a|b\" | 'c>' | d", '|'), ["\"a|b\"", "'c>'", "d"]);
    }

    #[test]
    fn the_arrow_of_a_function_type_closes_no_bracket() {
        let nested = "Promise<{ stop: () => void }> | undefined";
        assert_eq!(split_outer(nested, '|'), ["Promise<{ stop: () => void }>", "undefined"]);
        assert_eq!(split_outer("(() => void) | null", '|'), ["(() => void)", "null"]);
        assert_eq!(split_outer("A<() => B> & C", '&'), ["A<() => B>", "C"]);
    }

    #[test]
    fn a_function_type_takes_the_union_after_its_arrow() {
        assert_eq!(split_outer("() => Promise<void> | null", '|'), ["() => Promise<void> | null"]);
        assert_eq!(split_outer("a: () => void; b?: C", ';'), ["a: () => void", "b?: C"]);
        assert!(is_function_type("(a: A) => B[]"));
        assert!(!is_function_type("((a: A) => B)[]"));
        assert_eq!(split_arrow("<T>(a: () => T) => A<T>"), Some(("<T>(a: () => T)", "A<T>")));
        assert_eq!(split_arrow("A<() => B>"), None);
    }
}
