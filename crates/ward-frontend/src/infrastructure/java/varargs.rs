//! Annotated varargs. Java writes `String @Nullable ... values`; tree-sitter-java 0.23.5 only
//! accepts the annotations after the ellipsis and reports a syntax error otherwise. Such a `@A ...`
//! is parsed as `... @A` (the same length), and the spans of the rebuilt tree are put back where
//! the source has them.

use ward_frontend_core::infrastructure::repair::Edit;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The quotes that open and close a text block.
const TEXT_BLOCK_QUOTES: [char; 3] = ['"', '"', '"'];

const ELLIPSIS: [char; 3] = ['.', '.', '.'];

/// One annotation group before an ellipsis: the group, the whitespace after it, then `...`.
struct Segment {
    /// Code-point offset of the group.
    start: usize,
    annotations: usize,
    gap: usize,
    /// Whether the whitespace between the group and the ellipsis has a line break.
    breaks_line: bool,
}

impl Segment {
    fn len(&self) -> usize {
        self.annotations + self.gap + ELLIPSIS.len()
    }

    /// Where a code point of the rewritten text is in the source.
    fn original(&self, offset: usize) -> usize {
        let dots = self.start + ELLIPSIS.len();
        if offset < dots {
            offset + self.annotations + self.gap
        } else if offset < dots + self.gap {
            offset - ELLIPSIS.len() + self.annotations
        } else {
            offset - ELLIPSIS.len() - self.gap
        }
    }

    /// The group behind the ellipsis, as the parse text has it.
    fn moved(&self, chars: &[char]) -> String {
        let gap = self.start + self.annotations;
        ELLIPSIS.iter().chain(&chars[gap..gap + self.gap]).chain(&chars[self.start..gap]).collect()
    }

    fn contains(&self, span: &Span) -> bool {
        span.start_offset() >= self.start && span.end_offset() <= self.start + self.len()
    }
}

/// The rewritten source and where it was rewritten.
pub(super) struct Swapped {
    pub(super) text: String,
    segments: Vec<Segment>,
}

/// The edit that moves each annotation group of `source` behind its ellipsis, by the byte where
/// the group starts.
pub(super) fn moves(source: &str) -> HashMap<usize, Edit> {
    if !source.contains("...") {
        return HashMap::new();
    }
    let chars: Vec<char> = source.chars().collect();
    let bytes: Vec<usize> = source.char_indices().map(|(at, _)| at).chain([source.len()]).collect();
    find(&chars)
        .iter()
        .map(|segment| {
            let range = bytes[segment.start]..bytes[segment.start + segment.len()];
            (range.start, Edit { range, replacement: segment.moved(&chars) })
        })
        .collect()
}

/// The source with the groups that start at the bytes `moved` says rewritten, or none when it
/// says none.
pub(super) fn swap(source: &str, moved: impl Fn(&Edit) -> bool) -> Option<Swapped> {
    let mut applied: Vec<Edit> = moves(source).into_values().filter(|edit| moved(edit)).collect();
    if applied.is_empty() {
        return None;
    }
    applied.sort_by_key(|edit| edit.range.start);
    let chars: Vec<char> = source.chars().collect();
    let segments = find(&chars)
        .into_iter()
        .filter(|segment| {
            let start = source.char_indices().nth(segment.start).map_or(0, |(at, _)| at);
            applied.binary_search_by_key(&start, |edit| edit.range.start).is_ok()
        })
        .collect();
    let mut text = source.to_owned();
    for edit in &applied {
        text.replace_range(edit.range.clone(), &edit.replacement);
    }
    Some(Swapped { text, segments })
}

fn find(chars: &[char]) -> Vec<Segment> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        i = match chars[i] {
            '/' if chars.get(i + 1) == Some(&'/') => skip_to(chars, i, &['\n']),
            '/' if chars.get(i + 1) == Some(&'*') => skip_block_comment(chars, i),
            '"' | '\'' => skip_literal(chars, i),
            '@' => match group(chars, i) {
                Some((segment, next)) => {
                    found.push(segment);
                    next
                }
                None => i + 1,
            },
            _ => i + 1,
        };
    }
    found
}

fn skip_to(chars: &[char], from: usize, stops: &[char]) -> usize {
    chars[from..]
        .iter()
        .position(|c| stops.contains(c))
        .map_or(chars.len(), |p| from + p)
}

fn skip_block_comment(chars: &[char], from: usize) -> usize {
    (from + 2..chars.len().saturating_sub(1))
        .find(|&j| chars[j] == '*' && chars[j + 1] == '/')
        .map_or(chars.len(), |j| j + 2)
}

/// Skips a string, a text block or a character literal.
fn skip_literal(chars: &[char], from: usize) -> usize {
    let quote = chars[from];
    let block = quote == '"' && chars.get(from + 1) == Some(&'"') && chars.get(from + 2) == Some(&'"');
    let mut j = from + if block { TEXT_BLOCK_QUOTES.len() } else { 1 };
    while j < chars.len() {
        if chars[j] == '\\' {
            j += 2;
            continue;
        }
        if block && chars[j..].starts_with(&TEXT_BLOCK_QUOTES) {
            return j + TEXT_BLOCK_QUOTES.len();
        }
        if !block && chars[j] == quote {
            return j + 1;
        }
        j += 1;
    }
    chars.len()
}

/// The annotations from `at`, when an ellipsis follows them.
fn group(chars: &[char], at: usize) -> Option<(Segment, usize)> {
    let mut end = annotation(chars, at)?;
    loop {
        let next = skip_whitespace(chars, end);
        if chars.get(next) == Some(&'@') {
            end = annotation(chars, next)?;
        } else if chars[next..].starts_with(&ELLIPSIS) {
            let segment = Segment {
                start: at,
                annotations: end - at,
                gap: next - end,
                breaks_line: chars[end..next].contains(&'\n'),
            };
            return Some((segment, next + ELLIPSIS.len()));
        } else {
            return None;
        }
    }
}

/// The end of the annotation at `at`: `@Name`, dotted, with an optional parenthesized argument list.
fn annotation(chars: &[char], at: usize) -> Option<usize> {
    let mut i = at + 1;
    let name_start = i;
    while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '$' | '.')) {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let after_name = skip_whitespace(chars, i);
    if chars.get(after_name) != Some(&'(') {
        return Some(i);
    }
    let mut depth = 0_usize;
    let mut j = after_name;
    while j < chars.len() {
        match chars[j] {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(j + 1);
                }
            }
            '"' | '\'' => {
                j = skip_literal(chars, j);
                continue;
            }
            _ => {}
        }
        j += 1;
    }
    None
}

fn skip_whitespace(chars: &[char], from: usize) -> usize {
    chars[from..]
        .iter()
        .position(|c| !c.is_whitespace())
        .map_or(chars.len(), |p| from + p)
}

impl Swapped {
    /// Puts the spans of the tree that was built from the rewritten text where the source has them.
    pub(super) fn restore(&self, tree: &mut SyntaxNode, source: &str) {
        let real = line_starts(source);
        let swapped = line_starts(&self.text);
        self.restore_node(tree, &real, &swapped);
    }

    fn restore_node(&self, node: &mut SyntaxNode, real: &[usize], swapped: &[usize]) {
        if let Some(segment) = self.segments.iter().find(|s| s.contains(&node.span)) {
            node.span = moved(&node.span, segment, real);
        } else {
            node.span = self.reline(&node.span, real, swapped);
        }
        for child in &mut node.children {
            self.restore_node(child, real, swapped);
        }
    }

    /// A span that starts or ends on the line where a rewritten group ends, after it, keeps its
    /// offsets, but its column is that of the source when the group's whitespace has a line break.
    fn reline(&self, span: &Span, real: &[usize], swapped: &[usize]) -> Span {
        let last = span.end_offset().saturating_sub(1).max(span.start_offset());
        let shifted = |offset: usize| {
            self.segments.iter().any(|segment| {
                let end = segment.start + segment.len();
                offset >= end
                    && segment.breaks_line
                    && position(swapped, offset).0 == position(swapped, end - 1).0
            })
        };
        let (start_shifted, end_shifted) = (shifted(span.start_offset()), shifted(last));
        if !start_shifted && !end_shifted {
            return *span;
        }
        let (start_line, start_column) = if start_shifted {
            let (line, column) = position(real, span.start_offset());
            (line, column + 1)
        } else {
            (span.start_line(), span.start_column())
        };
        let (end_line, end_column) = if end_shifted {
            let (line, column) = position(real, last);
            (line, column + 1)
        } else {
            (span.end_line(), span.end_column())
        };
        Span::new(
            start_line,
            start_column,
            end_line,
            end_column,
            span.start_offset(),
            span.end_offset(),
        )
        .unwrap_or(*span)
    }
}

fn moved(span: &Span, segment: &Segment, starts: &[usize]) -> Span {
    let start = segment.original(span.start_offset());
    let end = if span.end_offset() > span.start_offset() {
        segment.original(span.end_offset() - 1) + 1
    } else {
        start
    };
    let (start_line, start_column) = position(starts, start);
    let (end_line, end_column) = position(starts, end.saturating_sub(1).max(start));
    Span::new(start_line, start_column + 1, end_line, end_column + 1, start, end).unwrap_or(*span)
}

/// The code-point offset at which each line starts; only `\n` starts a line.
fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            source
                .chars()
                .enumerate()
                .filter(|(_, c)| *c == '\n')
                .map(|(i, _)| i + 1),
        )
        .collect()
}

/// The 1-based line and 0-based code-point column of an offset.
fn position(starts: &[usize], offset: usize) -> (usize, usize) {
    let line = starts.partition_point(|&s| s <= offset);
    (line, offset - starts[line - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_annotation_before_an_ellipsis_moves_after_it_with_the_same_length() {
        let source = "void f(String @A(1) @B  ... v) {}";
        let swapped = swap(source, |_| true).map(|s| s.text);
        assert_eq!(swapped.as_deref(), Some("void f(String ...  @A(1) @B v) {}"));
    }

    #[test]
    fn comments_strings_and_other_annotations_are_left_alone() {
        for source in ["// @A ...\nclass C {}", "String s = \"@A ...\";", "@Deprecated class C {}"] {
            assert!(moves(source).is_empty(), "{source}");
        }
    }
}
