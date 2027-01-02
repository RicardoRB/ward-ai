//! Checks on where Javadoc text, tags and leading asterisks sit.
use crate::domain::checks::javadoc::comment_tags::COMMENT_OPENING;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::javadoc::comment_tags::{Row, comment_text, is_javadoc, rows_of, tags_of};
use crate::domain::checks::javadoc::javadoc_regions::{Kind, regions};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn char_index(whole: &str, part: &str) -> usize {
    whole
        .find(part)
        .map_or(0, |byte| whole[..byte].chars().count())
}

fn javadocs(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root)
        .into_iter()
        .filter(|n| is_javadoc(n))
        .collect()
}

// ---- paragraphs ----

fn paragraph_problem(
    rows: &[Row],
    index: usize,
    content: bool,
    markdown: bool,
) -> Option<&'static str> {
    let written = rows[index].content();
    let previous_empty = rows[index - 1].content().is_empty();
    if written.starts_with("<p>") {
        return (!previous_empty).then_some("a paragraph tag must follow an empty line");
    }
    let starts = !written.is_empty() && !written.starts_with('<') && previous_empty && content;
    (!markdown && starts).then_some("an empty line must be followed by a paragraph tag")
}

/// The opening tags of the elements a paragraph may open in: it is their first content, with nothing
/// before it to be separated from.
const CONTAINERS: [&str; 5] = ["<li", "<blockquote", "<div", "<td", "<th"];

/// Whether `before` ends with the opening tag of a container, with or without attributes.
fn opens_a_container(before: &str) -> bool {
    let before = before.trim_end();
    before.ends_with('>')
        && before.rfind('<').is_some_and(|at| {
            let tag = &before[at..before.len() - 1];
            let name = tag.split_whitespace().next().unwrap_or_default();
            CONTAINERS.iter().any(|c| name.eq_ignore_ascii_case(c))
        })
}

fn paragraph_hits(comment: &SyntaxNode, markdown: bool) -> Vec<Hit> {
    let rows = rows_of(comment);
    let written_chars: Vec<char> = comment_text(comment).chars().collect();
    let inside = regions(&written_chars);
    let mut content = !rows[0].content().is_empty();
    let mut hits = Vec::new();
    let mut in_pre = false;
    let mut before = rows[0].content();
    for index in 1..rows.len() {
        let written = rows[index].content();
        let start = rows[index].offset_in(comment.span);
        let literal = inside.iter().any(|r| r.kind == Kind::Literal && r.holds(start));
        if written.starts_with('@') && !written.starts_with("{@") && !literal {
            break;
        }
        // A code sample keeps its own empty lines and indentation.
        let was_in_pre = in_pre;
        if written.contains("<pre") && !written.contains("</pre>") {
            in_pre = true;
        } else if written.contains("</pre>") {
            in_pre = false;
        }
        if was_in_pre || literal {
            content |= !written.is_empty();
            continue;
        }
        let nested = written.starts_with("<p>") && opens_a_container(&before);
        if !written.is_empty() {
            before.clone_from(&written);
        }
        if !nested
            && !written.starts_with("{@snippet")
            && let Some(problem) = paragraph_problem(&rows, index, content, markdown)
        {
            let at = char_index(&rows[index].text, &written);
            hits.push(Hit::with(rows[index].at(at, comment.span), problem));
        }
        content |= !written.is_empty();
    }
    hits
}

/// A paragraph tag after a text line, or a text line after an empty line without one.
pub fn javadoc_paragraph(markdown: bool) -> FindBoxed {
    Box::new(move |root, _| {
        javadocs(root)
            .into_iter()
            .flat_map(|c| paragraph_hits(c, markdown))
            .collect()
    })
}

// ---- layout ----

static INLINE_TAG: LazyLock<Builtin> = LazyLock::new(|| regex("\\{@[^}]*}"));

fn blank_inline_tags(row: &str) -> String {
    let mut chars: Vec<char> = row.chars().collect();
    for found in INLINE_TAG.captures_all(row) {
        if let Some((start, end)) = found.range(0) {
            chars[start..end].fill(' ');
        }
    }
    chars.into_iter().collect()
}

/// `text` without the spaces and HTML tags that end it, which show nothing.
fn without_trailing_markup(text: &str) -> &str {
    let mut rest = text.trim();
    while rest.ends_with('>')
        && let Some(at) = rest.rfind('<')
    {
        rest = rest[..at].trim_end();
    }
    rest
}

/// Whether an at sign after `before` reads as a block tag: it opens the text of the comment or
/// follows a whole sentence. In the middle of a sentence it is a word of that sentence.
fn opens_a_tag(before: &str) -> bool {
    if !before.ends_with(char::is_whitespace)
        && !before.ends_with('>')
        && !before.ends_with(COMMENT_OPENING)
    {
        return false;
    }
    let text = before.trim_start().trim_start_matches(COMMENT_OPENING).trim_start_matches('*');
    let text = without_trailing_markup(text);
    text.is_empty() || text.ends_with(['.', '!', '?'])
}

/// A one-line Javadoc that holds a block tag.
pub fn single_line_javadoc() -> FindBoxed {
    let block = regex(
        "@(?:author|deprecated|exception|hidden|param|provides|return|see|serial|serialData|serialField|since|throws|uses|version|apiNote|implSpec|implNote)\\b",
    );
    Box::new(move |root, _| {
        javadocs(root)
            .into_iter()
            .filter_map(|comment| {
                let rows = rows_of(comment);
                if rows.len() != 1 {
                    return None;
                }
                let row = blank_inline_tags(&rows[0].text);
                let chars: Vec<char> = row.chars().collect();
                let start = block
                    .captures_all(&row)
                    .into_iter()
                    .filter_map(|found| found.range(0))
                    .map(|(start, _)| start)
                    .find(|&start| opens_a_tag(&chars[..start].iter().collect::<String>()))?;
                Some(Hit::at(rows[0].at(start, comment.span)))
            })
            .collect()
    })
}

/// Text on the opening line of a multi-line Javadoc.
pub fn javadoc_content_location() -> FindBoxed {
    Box::new(|root, _| {
        javadocs(root)
            .into_iter()
            .filter_map(|comment| {
                let rows = rows_of(comment);
                if rows.len() < 2 {
                    return None;
                }
                let chars: Vec<char> = rows[0].text.chars().collect();
                let mut position = char_index(&rows[0].text, COMMENT_OPENING) + COMMENT_OPENING.len();
                while position < chars.len() && chars[position].is_whitespace() {
                    position += 1;
                }
                // A first line of asterisks alone, as in `/*****`, holds no text.
                let decoration = chars[position.min(chars.len())..]
                    .iter()
                    .all(|c| *c == '*' || c.is_whitespace());
                let closes = chars[position.min(chars.len())..].starts_with(&['*', '/']);
                (position < chars.len() && !closes && !decoration)
                    .then(|| Hit::at(rows[0].at(position, comment.span)))
            })
            .collect()
    })
}

/// A first block tag that follows text with no empty line between.
pub fn require_empty_line_before_block_tag_group() -> FindBoxed {
    Box::new(|root, _| {
        javadocs(root)
            .into_iter()
            .filter_map(|comment| {
                let rows = rows_of(comment);
                let first = tags_of(comment).into_iter().next()?;
                let index = first.span.start_line() - comment.span.start_line();
                (index >= 1 && index <= rows.len() && !rows[index - 1].content().is_empty())
                    .then(|| Hit::at(first.span))
            })
            .collect()
    })
}

// ---- asterisks ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asterisk {
    Align,
    Missing,
    Whitespace,
}

fn asterisk_hits(comment: &SyntaxNode, mode: Asterisk) -> Vec<Hit> {
    let mut hits = Vec::new();
    for row in rows_of(comment).into_iter().filter(|r| r.index > 0) {
        let chars: Vec<char> = row.text.chars().collect();
        let lead = row.lead();
        if lead >= chars.len() {
            continue;
        }
        let asterisk = chars[lead] == '*';
        let flagged = match mode {
            Asterisk::Align => asterisk && lead != comment.span.start_column(),
            Asterisk::Missing => !asterisk,
            Asterisk::Whitespace => {
                asterisk
                    && chars
                        .get(lead + 1)
                        .is_some_and(|next| !next.is_whitespace() && *next != '/')
            }
        };
        if flagged {
            let at = if mode == Asterisk::Whitespace {
                lead + 1
            } else {
                lead
            };
            hits.push(Hit::at(row.at(at, comment.span)));
        }
    }
    hits
}

fn asterisk(mode: Asterisk) -> FindBoxed {
    Box::new(move |root, _| {
        javadocs(root)
            .into_iter()
            .flat_map(|c| asterisk_hits(c, mode))
            .collect()
    })
}

/// A leading asterisk that is not under the first one.
pub fn javadoc_leading_asterisk_align() -> FindBoxed {
    asterisk(Asterisk::Align)
}

/// A Javadoc line with no leading asterisk.
pub fn javadoc_missing_leading_asterisk() -> FindBoxed {
    asterisk(Asterisk::Missing)
}

/// A leading asterisk with no space after it.
pub fn javadoc_missing_whitespace_after_asterisk() -> FindBoxed {
    asterisk(Asterisk::Whitespace)
}

fn is_block_comment(node: &SyntaxNode) -> bool {
    let written = comment_text(node);
    node.kind == "comment"
        && written.starts_with("/*")
        && (!written.starts_with("/**") || written == "/**/")
}

/// A line of a block comment with no leading asterisk.
pub fn multiline_comment_leading_asterisk_presence() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in all_descendants(root)
            .into_iter()
            .filter(|n| is_block_comment(n))
        {
            for row in rows_of(comment).into_iter().filter(|r| r.index > 0) {
                let chars: Vec<char> = row.text.chars().collect();
                let lead = row.lead();
                if !(lead < chars.len() && chars[lead] == '*') {
                    hits.push(Hit::at(row.at(lead.min(chars.len()), comment.span)));
                }
            }
        }
        hits
    })
}
