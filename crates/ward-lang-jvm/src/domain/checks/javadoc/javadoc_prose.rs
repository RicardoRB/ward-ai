//! Checks on the prose of Javadoc: characters HTML would misread, and an exception tag for a
//! checked exception that the method never declares.
use crate::domain::checks::javadoc::comment_tags::COMMENT_OPENING;
use crate::domain::checks::javadoc::comment_tags::{MODIFIER_KINDS, Row, documented_by, is_javadoc, kinds_of, methods, rows_of, tags_of};
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

/// The HTML elements Javadoc text may use.
const HTML: [&str; 47] = [
    "a", "abbr", "b", "blockquote", "br", "caption", "cite", "code", "dd", "del", "dfn", "div", "dl", "dt",
    "em", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "i", "img", "ins", "kbd", "li", "ol", "p", "pre", "q",
    "s", "samp", "small", "span", "strike", "strong", "sub", "sup", "table", "tbody", "td", "tfoot", "th",
    "thead", "tr", "ul",
];

/// Checked exceptions that Java code commonly documents.
const CHECKED: [&str; 14] = [
    "Exception",
    "Throwable",
    "IOException",
    "FileNotFoundException",
    "InterruptedException",
    "SQLException",
    "TimeoutException",
    "ExecutionException",
    "ClassNotFoundException",
    "CloneNotSupportedException",
    "URISyntaxException",
    "GeneralSecurityException",
    "ReflectiveOperationException",
    "NoSuchMethodException",
];

fn javadocs(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root).into_iter().filter(|n| is_javadoc(n)).collect()
}

/// The characters of a row that hold prose: after `/**` or the leading asterisks, before `*/`.
fn prose_bounds(row: &Row, chars: &[char]) -> (usize, usize) {
    let end = if chars.ends_with(&['*', '/']) { chars.len() - 2 } else { chars.len() };
    let mut start = if row.index == 0 { COMMENT_OPENING.len() } else { 0 };
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    if row.index > 0 {
        while start < end && chars[start] == '*' {
            start += 1;
        }
        while start < end && chars[start].is_whitespace() {
            start += 1;
        }
    }
    (start.min(end), end)
}

fn starts_with_at(chars: &[char], at: usize, word: &str) -> bool {
    word.chars().enumerate().all(|(i, w)| chars.get(at + i) == Some(&w))
}

/// Whether an HTML tag opens at `at`: `<`, an optional `/`, an element name and a delimiter.
fn html_tag_at(chars: &[char], at: usize) -> bool {
    let mut p = at + 1;
    if chars.get(p) == Some(&'/') {
        p += 1;
    }
    let name: String = chars[p.min(chars.len())..].iter().take_while(|c| c.is_ascii_alphanumeric()).collect();
    let after = chars.get(p + name.chars().count());
    HTML.contains(&name.to_ascii_lowercase().as_str()) && after.is_none_or(|c| c.is_whitespace() || *c == '>' || *c == '/')
}

/// Whether a character reference such as `&lt;` or `&#60;` starts at `at`.
fn entity_at(chars: &[char], at: usize) -> bool {
    let body: String = chars[at + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '#').collect();
    let after = chars.get(at + 1 + body.chars().count());
    !body.is_empty() && after == Some(&';')
}

#[derive(Default)]
struct Scan {
    braces: usize,
    in_tag: bool,
    in_note: bool,
}

impl Scan {
    /// Moves over the prose of one row and returns the offsets of the characters HTML misreads.
    fn row(&mut self, chars: &[char], (start, end): (usize, usize)) -> Vec<usize> {
        let mut found = Vec::new();
        let mut p = start;
        if self.braces == 0 && !self.in_tag && !self.in_note && chars.get(p) == Some(&'@') {
            p = block_tag_rest(chars, p, end);
        }
        while p < end {
            p += self.step(chars, p, &mut found);
        }
        found
    }

    fn step(&mut self, chars: &[char], p: usize, found: &mut Vec<usize>) -> usize {
        let c = chars[p];
        if self.in_note {
            self.in_note = !starts_with_at(chars, p, "-->");
        } else if self.in_tag {
            self.in_tag = c != '>';
        } else if self.braces > 0 {
            match c {
                '{' => self.braces += 1,
                '}' => self.braces -= 1,
                _ => {}
            }
        } else if c == '{' && chars.get(p + 1) == Some(&'@') {
            self.braces = 1;
            return 2;
        } else if c == '<' && starts_with_at(chars, p, "<!--") {
            self.in_note = true;
        } else if c == '<' && html_tag_at(chars, p) {
            self.in_tag = true;
        } else if c == '<' || c == '>' || (c == '&' && !entity_at(chars, p)) {
            found.push(p);
        }
        1
    }
}

/// Past the name of a block tag, and past a `<T>` word after `@param`, which names a type parameter.
fn block_tag_rest(chars: &[char], at: usize, end: usize) -> usize {
    let name_end = (at..end).find(|&i| chars[i].is_whitespace()).unwrap_or(end);
    let name: String = chars[at..name_end].iter().collect();
    let mut p = name_end;
    while p < end && chars[p].is_whitespace() {
        p += 1;
    }
    if name == "@param" && chars.get(p) == Some(&'<') {
        p = (p..end).find(|&i| chars[i].is_whitespace()).unwrap_or(end);
    }
    p
}

/// A `<`, `>` or `&` in Javadoc prose that HTML reads as markup, outside the inline tags that show
/// their text as written.
pub fn unescaped_entity() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            let mut scan = Scan::default();
            for row in rows_of(comment) {
                let chars: Vec<char> = row.text.chars().collect();
                let bounds = prose_bounds(&row, &chars);
                for at in scan.row(&chars, bounds) {
                    hits.push(Hit::with(row.at(at, comment.span), chars[at].to_string()));
                }
            }
        }
        hits
    })
}

pub(super) fn documented_exception(description: &str) -> &str {
    let words = description.split_whitespace();
    let word = words.clone().find(|w| !w.starts_with("{@link")).unwrap_or_default();
    let name = word.trim_matches(|c: char| c == '}' || c == '#' || c == ',');
    name.rsplit('.').next().unwrap_or_default()
}

/// A `@throws` tag for a well-known checked exception on a method that has no `throws` clause.
pub fn invalid_throws() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &methods) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else { continue };
            if kid(visit.node, "'throws'").is_some() {
                continue;
            }
            for tag in tags_of(comment) {
                let named = documented_exception(&tag.description);
                if matches!(tag.name.as_str(), "@throws" | "@exception") && CHECKED.contains(&named) {
                    hits.push(Hit::with(tag.span, named));
                }
            }
        }
        hits
    })
}
