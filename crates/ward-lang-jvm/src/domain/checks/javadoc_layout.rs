//! Checks on where Javadoc text, tags and leading asterisks sit.
use super::javadoc::COMMENT_OPENING;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;
use super::javadoc::{Row, comment_text, is_javadoc, rows_of, tags_of};
use super::support::{FindBoxed, Hit, all_descendants};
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

fn paragraph_hits(comment: &SyntaxNode, markdown: bool) -> Vec<Hit> {
    let rows = rows_of(comment);
    let mut content = !rows[0].content().is_empty();
    let mut hits = Vec::new();
    let mut in_pre = false;
    for index in 1..rows.len() {
        let written = rows[index].content();
        if written.starts_with('@') && !written.starts_with("{@") {
            break;
        }
        // A code sample keeps its own empty lines and indentation.
        let was_in_pre = in_pre;
        if written.contains("<pre") && !written.contains("</pre>") {
            in_pre = true;
        } else if written.contains("</pre>") {
            in_pre = false;
        }
        if was_in_pre {
            content |= !written.is_empty();
            continue;
        }
        if let Some(problem) = paragraph_problem(&rows, index, content, markdown) {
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
                let found = block.captures(&blank_inline_tags(&rows[0].text))?;
                let (start, _) = found.range(0)?;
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
