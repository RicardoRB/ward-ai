//! Javadoc checks on HTML written where an inline tag reads better, and on a tag a project requires.
use super::javadoc::{MODIFIER_KINDS, documented_by, is_javadoc, kinds_of, rows_of, tags_of};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::regex::JavaRegex;

const INLINE_TAGS: [&str; 3] = ["{@code", "{@literal", "{@snippet"];
const ENTITIES: [&str; 5] = ["&lt;", "&gt;", "&amp;", "&quot;", "&apos;"];

/// The characters of a comment's rows, each with its row and its place in that row.
struct Flat {
    chars: Vec<char>,
    at: Vec<(usize, usize)>,
}

fn flatten(comment: &SyntaxNode) -> (Flat, Vec<super::javadoc::Row>) {
    let rows = rows_of(comment);
    let mut flat = Flat { chars: Vec::new(), at: Vec::new() };
    for (index, row) in rows.iter().enumerate() {
        for (place, c) in row.text.chars().enumerate() {
            flat.chars.push(c);
            flat.at.push((index, place));
        }
        flat.chars.push('\n');
        flat.at.push((index, row.text.chars().count()));
    }
    (flat, rows)
}

fn starts(chars: &[char], at: usize, word: &str) -> bool {
    word.chars().enumerate().all(|(i, w)| chars.get(at + i).is_some_and(|c| c.eq_ignore_ascii_case(&w)))
}

fn find_from(chars: &[char], from: usize, word: &str) -> Option<usize> {
    (from..chars.len()).find(|&i| starts(chars, i, word))
}

/// The end of the braces that open at `at`.
fn brace_end(chars: &[char], at: usize) -> usize {
    let mut depth = 0;
    for (i, c) in chars.iter().enumerate().skip(at) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    chars.len()
}

/// A top-level stretch of a comment: an inline tag that shows its text as written, or a `code` or
/// `pre` element.
struct Region {
    start: usize,
    end: usize,
    /// The element name, empty for an inline tag.
    element: &'static str,
    /// Where the content of the element starts and ends.
    content: (usize, usize),
}

fn regions(chars: &[char]) -> Vec<Region> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' && INLINE_TAGS.iter().any(|t| starts(chars, i, t)) {
            let end = brace_end(chars, i);
            found.push(Region { start: i, end, element: "", content: (i, end) });
            i = end;
            continue;
        }
        let element = [("code", "<code>", "</code>"), ("pre", "<pre>", "</pre>")]
            .into_iter()
            .find(|(_, open, _)| starts(chars, i, open));
        if let Some((name, open, close)) = element
            && let Some(closing) = find_from(chars, i + open.len(), close)
        {
            let end = closing + close.len();
            found.push(Region { start: i, end, element: name, content: (i + open.len(), closing) });
            i = end;
            continue;
        }
        i += 1;
    }
    found
}

fn balanced(content: &[char]) -> bool {
    let mut depth = 0_i32;
    for c in content {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// A `code` or `pre` element, written as HTML, that `{@code}` or `{@snippet}` would show as written:
/// its content has balanced braces, no markup, no entity, no inline tag and does not start with a star.
pub fn prefer_code_or_snippet() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in all_descendants(root).into_iter().filter(|n| is_javadoc(n)) {
            let (flat, rows) = flatten(comment);
            for region in regions(&flat.chars).into_iter().filter(|r| !r.element.is_empty()) {
                let content = &flat.chars[region.content.0..region.content.1];
                let plain = !content.iter().any(|c| matches!(c, '<' | '&')) && !content.windows(2).any(|w| w == ['{', '@']);
                let first = content.iter().position(|c| !c.is_whitespace());
                let starred = first.is_some_and(|at| content[at] == '*' && !content[..at].contains(&'\n'));
                if plain && !starred && !content.is_empty() && balanced(content) {
                    let (row, place) = flat.at[region.start];
                    hits.push(Hit::with(rows[row].at(place, comment.span), region.element));
                }
            }
        }
        hits
    })
}

/// The HTML start and end tags of a comment, from `<` to `>`. An inline tag cannot stand inside one,
/// so an entity in an attribute value, such as a `href`, has to stay.
fn html_tags(chars: &[char]) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let opens = chars[at] == '<' && chars.get(at + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == '/');
        let end = opens.then(|| chars[at + 1..].iter().position(|c| matches!(c, '<' | '>'))).flatten();
        match end.filter(|&end| chars[at + 1 + end] == '>') {
            Some(end) => {
                found.push(at..at + end + 2);
                at += end + 2;
            }
            None => at += 1,
        }
    }
    found
}

/// An HTML entity for `<`, `>`, `&` or a quote outside `{@code}`, `{@literal}`, `{@snippet}`, `code` and `pre`.
pub fn prefer_literal() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in all_descendants(root).into_iter().filter(|n| is_javadoc(n)) {
            let (flat, rows) = flatten(comment);
            let inside = regions(&flat.chars);
            let markup = html_tags(&flat.chars);
            let written = |i: &usize| {
                !inside.iter().any(|r| (r.start..r.end).contains(i)) && !markup.iter().any(|tag| tag.contains(i))
            };
            for i in (0..flat.chars.len()).filter(written) {
                if let Some(entity) = ENTITIES.iter().find(|e| starts(&flat.chars, i, e)) {
                    let (row, place) = flat.at[i];
                    hits.push(Hit::with(rows[row].at(place, comment.span), *entity));
                }
            }
        }
        hits
    })
}

/// The Javadoc of a declaration of one of `kinds` that lacks the tag the project requires, or has it
/// with a text that does not match `format`. A declaration with no Javadoc is left to the rules on
/// missing comments.
pub fn write_tag(tag: String, format: Option<JavaRegex>, kinds: Vec<String>) -> FindBoxed {
    let wanted = if tag.starts_with('@') { tag } else { format!("@{tag}") };
    Box::new(move |root, _| {
        if wanted == "@" {
            return Vec::new();
        }
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| kinds.iter().any(|kind| kind == k)) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else { continue };
            let tags: Vec<_> = tags_of(comment).into_iter().filter(|t| t.name == wanted).collect();
            if tags.is_empty() {
                hits.push(Hit::with(comment.span, format!("has no {wanted} tag")));
            }
            for found in tags.iter().filter(|t| format.as_ref().is_some_and(|f| !f.is_match(&t.description))) {
                hits.push(Hit::with(found.span, format!("has a {wanted} tag that does not match the format")));
            }
        }
        hits
    })
}
