//! The stretches of a documentation comment that are not read as tags: inline tags, HTML comments
//! and preformatted blocks. Only a stretch that is closed counts, so an unbalanced brace or an
//! unclosed element never hides the rest of a comment.

/// What a stretch of a comment holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// An inline tag that shows its text as written: `{@code}`, `{@literal}` or `{@snippet}`.
    Literal,
    /// Any other inline tag.
    Inline,
    /// An HTML comment.
    Hidden,
    /// A `<pre>` element.
    Preformatted,
}

/// A closed stretch, in characters from the start of the comment text.
pub(super) struct Region {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) kind: Kind,
}

impl Region {
    /// Whether `at` is past the opening character and before the end.
    pub(super) fn holds(&self, at: usize) -> bool {
        self.start < at && at < self.end
    }
}

fn starts(chars: &[char], at: usize, word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(i, w)| chars.get(at + i).is_some_and(|c| c.eq_ignore_ascii_case(&w)))
}

/// The position after the next `word` from `from` on.
fn end_of(chars: &[char], from: usize, word: &str) -> Option<usize> {
    (from..chars.len())
        .find(|&at| starts(chars, at, word))
        .map(|at| at + word.chars().count())
}

/// The position after the brace that closes the one at `at`.
fn closing_brace(chars: &[char], at: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (i, c) in chars.iter().enumerate().skip(at) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn inline_kind(chars: &[char], at: usize) -> Kind {
    let literal = ["{@code", "{@literal", "{@snippet"];
    if literal.iter().any(|tag| starts(chars, at, tag)) {
        Kind::Literal
    } else {
        Kind::Inline
    }
}

const HTML_COMMENT: &str = "<!--";
const PREFORMATTED: &str = "<pre";

fn region_at(chars: &[char], at: usize) -> Option<Region> {
    let (end, kind) = if starts(chars, at, "{@") {
        (closing_brace(chars, at)?, inline_kind(chars, at))
    } else if starts(chars, at, HTML_COMMENT) && (at == 0 || chars[at - 1] != '`') {
        (end_of(chars, at + HTML_COMMENT.len(), "-->")?, Kind::Hidden)
    } else if starts(chars, at, PREFORMATTED) {
        (end_of(chars, at + PREFORMATTED.len(), "</pre>")?, Kind::Preformatted)
    } else {
        return None;
    };
    Some(Region { start: at, end, kind })
}

/// The closed stretches of a comment, in order. A `<pre>` element may hold inline tags and HTML
/// comments, which are listed after it; the other stretches hold nothing of their own.
pub(super) fn regions(chars: &[char]) -> Vec<Region> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match region_at(chars, at) {
            Some(region) => {
                at = if region.kind == Kind::Preformatted {
                    at + 1
                } else {
                    region.end
                };
                found.push(region);
            }
            None => at += 1,
        }
    }
    found
}

/// The characters of `chars` with every stretch of one of `kinds` replaced by spaces; line ends stay.
pub(super) fn blanked(chars: &[char], kinds: &[Kind]) -> Vec<char> {
    let mut out = chars.to_vec();
    for region in regions(chars).iter().filter(|r| kinds.contains(&r.kind)) {
        for c in &mut out[region.start..region.end] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    }
    out
}
