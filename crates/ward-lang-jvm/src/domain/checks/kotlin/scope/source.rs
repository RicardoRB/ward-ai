//! Reads the source text around Kotlin declarations for the scope checks. The scopes keep the name
//! spans but not the modifiers, so a check reads the words written before the name on its line.
//! Offsets count code points, as the spans do.

use ward_analysis_api::domain::ir::Span;

/// The text of a unit as code points, which the offsets of its spans index.
pub struct Source {
    chars: Vec<char>,
}

/// The text of the source and its positions.
impl Source {
    /// The code points of `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
        }
    }

    /// The text from `start` up to `end`, both clamped to the text.
    #[must_use]
    pub fn slice(&self, start: usize, end: usize) -> String {
        let end = end.min(self.chars.len());
        self.chars[start.min(end)..end].iter().collect()
    }

    fn line_start(&self, offset: usize) -> usize {
        if offset == 0 {
            return 0;
        }
        let end = offset.min(self.chars.len());
        self.chars[..end]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |index| index + 1)
    }

    fn header_end(&self, start: usize) -> usize {
        let from = start.min(self.chars.len());
        self.chars[from..]
            .iter()
            .position(|&c| c == '{')
            .map_or(self.chars.len(), |index| from + index)
    }

    /// The text from the start of the line of `name` up to the name.
    #[must_use]
    pub fn prefix_on_line(&self, name: Span) -> String {
        self.slice(self.line_start(name.start_offset()), name.start_offset())
    }

    /// The text from `start` up to the first opening brace, the declaration's header.
    #[must_use]
    pub fn header(&self, start: usize) -> String {
        self.slice(start, self.header_end(start))
    }
}

/// Questions about the declarations and the uses of a name.
impl Source {
    /// The modifiers of a function written before its `fun` keyword, from its start.
    #[must_use]
    pub fn modifiers_before_fun(&self, start: usize) -> String {
        let header = self.header(start);
        match word_starts(&header, "fun").first() {
            Some(&fun) => header.chars().take(fun).collect(),
            None => header,
        }
    }

    /// The modifiers of a type written before its `class`, `interface` or `object` keyword, from
    /// its start; a modifier of the primary constructor does not count.
    #[must_use]
    pub fn modifiers_before_type(&self, start: usize) -> String {
        let header = self.header(start);
        let keyword = ["class", "interface", "object"]
            .iter()
            .filter_map(|word| word_starts(&header, word).first().copied())
            .min();
        match keyword {
            Some(at) => header.chars().take(at).collect(),
            None => header,
        }
    }

    /// Whether the declaration has an annotation on its line or on the line before it.
    #[must_use]
    pub fn annotated(&self, name: Span) -> bool {
        let start = self.line_start(name.start_offset());
        let previous_annotated = start > 0
            && self
                .slice(self.line_start(start - 1), start)
                .trim()
                .starts_with('@');
        self.prefix_on_line(name).contains('@') || previous_annotated
    }

    /// Whether the declaration has an annotation other than `except`, on its line or on the
    /// consecutive annotation lines before it. A function that only `except` marks is still an
    /// ordinary function.
    #[must_use]
    pub fn annotated_besides(&self, name: Span, except: &str) -> bool {
        let mut written = self.prefix_on_line(name);
        let mut start = self.line_start(name.start_offset());
        while start > 0 {
            let previous = self.line_start(start - 1);
            let line = self.slice(previous, start);
            if !line.trim().starts_with('@') {
                break;
            }
            written.push_str(&line);
            start = previous;
        }
        annotations(&written).iter().any(|name| name != except)
    }

    /// Whether the identifier occurs anywhere in the text outside the declaration itself.
    #[must_use]
    pub fn used_elsewhere(&self, name: &str, declaration: Span) -> bool {
        word_starts_in(&self.chars, name)
            .into_iter()
            .any(|at| at < declaration.start_offset() || at >= declaration.end_offset())
    }

    /// Whether the text writes `$name` as a string template outside the declaration, which the
    /// whole-word search of `used_elsewhere` does not see since it counts `$` as a word character.
    #[must_use]
    pub fn used_in_template(&self, name: &str, declaration: Span) -> bool {
        let written: Vec<char> = format!("${name}").chars().collect();
        self.chars.windows(written.len()).enumerate().any(|(at, window)| {
            window == written.as_slice()
                && self.chars.get(at + written.len()).is_none_or(|&c| !is_word(c))
                && (at < declaration.start_offset() || at >= declaration.end_offset())
        })
    }
}

/// Whether the word occurs in the text as a whole word.
#[must_use]
pub fn has_word(text: &str, word: &str) -> bool {
    !word_starts(text, word).is_empty()
}

/// A character of a word in a Java pattern, `\w` or `$`.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

fn word_starts(text: &str, word: &str) -> Vec<usize> {
    let chars: Vec<char> = text.chars().collect();
    word_starts_in(&chars, word)
}

/// The code-point offsets where `word` occurs as a whole word.
fn word_starts_in(chars: &[char], word: &str) -> Vec<usize> {
    let wanted: Vec<char> = word.chars().collect();
    if wanted.is_empty() || wanted.len() > chars.len() {
        return Vec::new();
    }
    (0..=chars.len() - wanted.len())
        .filter(|&at| {
            chars[at..at + wanted.len()] == wanted[..]
                && (at == 0 || !is_word(chars[at - 1]))
                && chars.get(at + wanted.len()).is_none_or(|&c| !is_word(c))
        })
        .collect()
}

/// The names of the annotations written in `text`: each `@` followed by word characters and dots.
fn annotations(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '@' {
            continue;
        }
        let mut name = String::new();
        while let Some(&next) = chars.peek() {
            if !(next.is_ascii_alphanumeric() || next == '_' || next == '.') {
                break;
            }
            name.push(next);
            chars.next();
        }
        if !name.is_empty() {
            found.push(name);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_whole_only_between_non_word_characters() {
        assert!(has_word("private fun a()", "private"));
        assert!(!has_word("privately fun", "private"));
        assert!(!has_word("$private", "private"));
    }

    #[test]
    fn an_annotation_other_than_the_exception_marks_a_declaration() {
        let source = Source::new("@Composable\n@Preview\nprivate fun a() {}");
        let name = Span::new(3, 13, 3, 13, 33, 34).expect("span");
        assert!(source.annotated_besides(name, "Composable"));
        let only = Source::new("@Composable\nprivate fun a() {}");
        let name = Span::new(2, 13, 2, 13, 24, 25).expect("span");
        assert!(!only.annotated_besides(name, "Composable"));
    }
}
