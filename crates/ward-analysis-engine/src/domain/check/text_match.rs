//! `text-pattern` (generic): looks for a pattern in the lines, code, comments, strings, file name
//! or header of a file.
use super::node_filter::NodeFilter;
use super::rule_check::RuleCheck;
use super::walk::{COMMENT_KIND, text, visits};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

const TEXT_FIELD: &str = "text";
const SKIPPED: &str = "skipped";

/// What a text pattern is looked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Each line.
    Lines,
    /// Each line with comments and string literals blanked.
    Code,
    /// Each comment node, or the nodes of the filter's kinds.
    Comments,
    /// Each comment node, a run of line comments below each other counting as its first line.
    CommentStarts,
    /// The nodes of the filter's kinds.
    Strings,
    /// Each comment node that follows code on its line.
    Trailing,
    /// The name of the file.
    Filename,
    /// The first lines of the file, as one text.
    Header,
}

/// The parameters of a text pattern.
#[derive(Debug, Clone)]
pub struct TextRule {
    /// What the pattern is looked for in.
    pub target: Target,
    /// The pattern, found anywhere in an item.
    pub pattern: JavaRegex,
    /// Whether at least `limit` items must match, instead of at most `limit`.
    pub required: bool,
    /// How many matches are allowed, or required.
    pub limit: usize,
    /// How many lines make the header.
    pub header_lines: usize,
    /// Whether a match is reported at the matched text instead of the line.
    pub at_match: bool,
    /// The kinds of node whose inner lines are data, not code: the `lines` target leaves out the
    /// lines between the first and the last line of such a node.
    pub skip_inside: BTreeSet<String>,
    /// The kinds of node that end the header of a file: the `comments` targets leave out the first
    /// comment of the file when it stands before the first of them and matches `header_pattern`.
    pub header_before: BTreeSet<String>,
    /// What marks the first comment as a header, such as a licence; every first comment before
    /// those kinds is one without it. Line comments on lines below each other are one comment.
    pub header_pattern: Option<JavaRegex>,
    /// The names of the files whose documentation comment before those kinds documents the file's
    /// declaration and is no header.
    pub documented_files: BTreeSet<String>,
    /// Whether the `lines` target reads a byte order mark that opens the file as a space.
    pub allow_byte_order_mark: bool,
}

/// Reports the items of a file that match, or the file when too few do.
#[derive(Debug, Clone)]
pub struct TextMatchCheck {
    filter: NodeFilter,
    rule: TextRule,
    message: String,
}

struct Item {
    text: String,
    span: Span,
}

impl TextMatchCheck {
    /// A check over `filter` (kinds and sources) with `rule`; `{value}` in `message` is the item's
    /// text, stripped, and `{max}` the limit.
    #[must_use]
    pub const fn new(filter: NodeFilter, rule: TextRule, message: String) -> Self {
        Self {
            filter,
            rule,
            message,
        }
    }

    fn items(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<Item> {
        match self.rule.target {
            Target::Lines => {
                // a space keeps the columns of the first line
                let text = unit.text().strip_prefix('\u{feff}').filter(|_| self.rule.allow_byte_order_mark);
                let text = text.map(|rest| format!(" {rest}"));
                self.outside_nodes(line_items(&lines_of(text.as_deref().unwrap_or_else(|| unit.text()))), root)
            }
            Target::Code => line_items(&code_lines(root, unit.text())),
            Target::Filename => vec![Item {
                text: unit
                    .path()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                span: file_start(),
            }],
            Target::Header => vec![self.header(unit.text())],
            Target::Comments | Target::Strings => self.node_items(root, unit),
            Target::CommentStarts => comment_starts(self.node_items(root, unit)),
            Target::Trailing => trailing_items(root, unit.text()),
        }
    }

    /// The lines that are not inside a node of the `skip_inside` kinds: the lines the node opens and
    /// continues on, not the one it closes on.
    fn outside_nodes(&self, items: Vec<Item>, root: &SyntaxNode) -> Vec<Item> {
        if self.rule.skip_inside.is_empty() {
            return items;
        }
        let inner: Vec<(usize, usize)> = visits(root, &|kind| self.rule.skip_inside.contains(kind))
            .into_iter()
            .map(|visit| {
                // a frontend may end a multi-line token on the line it starts, so its text counts too
                let span = visit.node.span;
                let spanned = span.start_line() + text(visit.node).matches('\n').count();
                (span.start_line(), span.end_line().max(spanned))
            })
            .collect();
        items
            .into_iter()
            .filter(|item| {
                let line = item.span.start_line();
                // the line that opens a multi-line node ends inside it, the line that closes it does not
                !inner.iter().any(|&(first, last)| first <= line && line < last)
            })
            .collect()
    }

    fn node_items(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<Item> {
        let kinds = if matches!(self.rule.target, Target::Comments | Target::CommentStarts) && self.filter.plain_kinds().is_empty()
        {
            BTreeSet::from([COMMENT_KIND.to_owned()])
        } else {
            self.filter.plain_kinds()
        };
        let header = self.header_spans(root);
        let name = unit.path().rsplit(['/', '\\']).next().unwrap_or_default();
        let documented = self.rule.documented_files.contains(name);
        visits(root, &|kind| kinds.contains(kind))
            .into_iter()
            .map(|visit| Item {
                text: written(visit.node),
                span: visit.node.span,
            })
            .filter(|item| {
                !header.contains(&item.span.start_offset()) || documented && item.text.starts_with("/**")
            })
            .collect()
    }

    /// Where the parts of the header comment start: the first comment of the file, with the line
    /// comments that go on from it, when it stands before the first node of the `header_before`
    /// kinds and matches the header pattern.
    fn header_spans(&self, root: &SyntaxNode) -> BTreeSet<usize> {
        let body_start = visits(root, &|kind| self.rule.header_before.contains(kind))
            .into_iter()
            .map(|visit| visit.node.span.start_offset())
            .min()
            .unwrap_or_default();
        let mut comments = visits(root, &|kind| kind == COMMENT_KIND)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| node.span.start_offset() < body_start);
        let Some(first) = comments.next() else {
            return BTreeSet::new();
        };
        let mut found = vec![first];
        for next in comments {
            let goes_on = found.last().is_some_and(|last| {
                written(last).starts_with("//")
                    && written(next).starts_with("//")
                    && next.span.start_line() == last.span.end_line() + 1
            });
            if !goes_on {
                break;
            }
            found.push(next);
        }
        let header = found.iter().map(|node| written(node)).collect::<Vec<_>>().join("\n");
        if self.rule.header_pattern.as_ref().is_some_and(|pattern| !pattern.is_match(&header)) {
            return BTreeSet::new();
        }
        found.into_iter().map(|node| node.span.start_offset()).collect()
    }

    fn header(&self, source: &str) -> Item {
        let lines = lines_of(source);
        let count = self.rule.header_lines.min(lines.len());
        Item {
            text: lines[..count].join("\n"),
            span: file_start(),
        }
    }

    fn report(&self, hit: &Item) -> RuleMatch {
        let span = if self.rule.at_match {
            self.match_span(hit)
        } else {
            hit.span
        };
        let message = self
            .message
            .replace("{value}", hit.text.trim())
            .replace("{max}", &self.rule.limit.to_string());
        RuleMatch::at(span, message)
    }

    fn match_span(&self, hit: &Item) -> Span {
        let Some(&(start, end)) = self.rule.pattern.find_all(&hit.text).first() else {
            return hit.span;
        };
        let line = hit.span;
        Span::new(
            line.start_line(),
            start + 1,
            line.start_line(),
            (end + 1).max(start + 1),
            line.start_offset() + start,
            line.start_offset() + end,
        )
        .unwrap_or(line)
    }
}

impl RuleCheck for TextMatchCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        if !self.filter.admits(unit.path()) {
            return Vec::new();
        }
        let items = self.items(root, unit);
        let hits: Vec<&Item> = items
            .iter()
            .filter(|item| self.rule.pattern.is_match(&item.text))
            .collect();
        if self.rule.required {
            return if hits.len() >= self.rule.limit {
                Vec::new()
            } else {
                vec![RuleMatch::at(file_start(), self.message.clone())]
            };
        }
        hits.iter()
            .skip(self.rule.limit)
            .map(|hit| self.report(hit))
            .collect()
    }
}

/// The text of a comment or string node.
fn written(node: &SyntaxNode) -> String {
    node.fields.get(TEXT_FIELD).cloned().unwrap_or_else(|| text(node))
}

/// The comments without the line comments that go on from the line above, at the same column.
fn comment_starts(comments: Vec<Item>) -> Vec<Item> {
    let mut above: Option<Span> = None;
    comments
        .into_iter()
        .filter(|comment| {
            let line = comment.text.starts_with("//").then_some(comment.span);
            let goes_on = matches!((above, line), (Some(before), Some(own))
                if own.start_line() == before.start_line() + 1 && own.start_column() == before.start_column());
            above = line;
            !goes_on
        })
        .collect()
}

fn file_start() -> Span {
    Span::new(1, 1, 1, 1, 0, 0).unwrap_or(Span::NOWHERE)
}

/// The lines of a text, split at `\r\n`, `\n` or `\r`; no line for an empty text.
fn lines_of(source: &str) -> Vec<String> {
    if source.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![String::new()];
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(String::new());
            }
            '\n' => lines.push(String::new()),
            other => lines.last_mut().unwrap_or(&mut String::new()).push(other),
        }
    }
    lines
}

fn line_items(lines: &[String]) -> Vec<Item> {
    let mut offset = 0;
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let length = line.chars().count();
            let span = Span::new(index + 1, 1, index + 1, length + 1, offset, offset + length)
                .unwrap_or(Span::NOWHERE);
            offset += length + 1;
            Item {
                text: line.clone(),
                span,
            }
        })
        .collect()
}

/// The lines that hold code and then a `#` comment. A `#` inside a string literal is not one.
fn trailing_items(root: &SyntaxNode, source: &str) -> Vec<Item> {
    let originals = lines_of(source);
    let mut blanked: Vec<Vec<char>> = originals.iter().map(|line| line.chars().collect()).collect();
    blank_strings(root, &mut blanked);
    let after_code = |line: &[char]| {
        line.iter()
            .position(|c| *c == '#')
            // a line that only closes brackets has no code of its own to comment
            .is_some_and(|at| line[..at].iter().any(|c| !c.is_whitespace() && !matches!(c, ')' | ']' | '}')))
    };
    line_items(&originals)
        .into_iter()
        .zip(&blanked)
        .zip(&originals)
        .filter(|((_, line), original)| after_code(line) && !tool_directive(line, original))
        .map(|((item, _), _)| item)
        .collect()
}

/// Comments that name a tool, such as `# type: ignore` or `# noqa`: they must stay on the line they apply to.
const DIRECTIVES: [&str; 12] =
    ["type:", "noqa", "pragma:", "fmt:", "pylint:", "ruff:", "mypy:", "pyright:", "isort:", "nosec", "flake8:", "yapf:"];

fn tool_directive(blanked: &[char], original: &str) -> bool {
    let Some(at) = blanked.iter().position(|c| *c == '#') else { return false };
    let comment: String = original.chars().skip(at + 1).collect();
    DIRECTIVES.iter().any(|directive| comment.trim_start().starts_with(directive))
}

fn blank_strings(node: &SyntaxNode, lines: &mut Vec<Vec<char>>) {
    if node.children.is_empty() && node.kind != COMMENT_KIND && (is_text(node) || is_prefixed_string(node)) {
        blank_span(node.span, node.fields.get(TEXT_FIELD).map_or("", String::as_str), lines);
    }
    node.children.iter().for_each(|child| blank_strings(child, lines));
}

/// The lines of the file with the text of comments and string literals replaced by blanks.
fn code_lines(root: &SyntaxNode, source: &str) -> Vec<String> {
    let mut lines: Vec<Vec<char>> = lines_of(source)
        .iter()
        .map(|line| line.chars().collect())
        .collect();
    blank_node(root, &mut lines);
    lines
        .into_iter()
        .map(|line| line.into_iter().collect())
        .collect()
}

fn blank_node(node: &SyntaxNode, lines: &mut Vec<Vec<char>>) {
    if node.kind == SKIPPED {
        blank_span(
            node.span,
            node.fields.get(SKIPPED).map_or("", String::as_str),
            lines,
        );
    } else if node.children.is_empty() && is_text(node) {
        blank_span(
            node.span,
            node.fields.get(TEXT_FIELD).map_or("", String::as_str),
            lines,
        );
    }
    node.children
        .iter()
        .for_each(|child| blank_node(child, lines));
}

/// A string literal whose text starts with a prefix such as `f`, `rb` or `u` before its quote.
fn is_prefixed_string(node: &SyntaxNode) -> bool {
    let own = node.fields.get(TEXT_FIELD).map_or("", String::as_str);
    let rest = own.trim_start_matches(['r', 'R', 'b', 'B', 'u', 'U', 'f', 'F']);
    node.kind == "STRING" && own.len() - rest.len() <= 2 && (rest.starts_with('"') || rest.starts_with('\''))
}

fn is_text(node: &SyntaxNode) -> bool {
    let own = node.fields.get(TEXT_FIELD).map_or("", String::as_str);
    node.kind == COMMENT_KIND
        || own.starts_with('"')
        || own.starts_with('\'')
        || own.starts_with("#\"")
}

fn blank_span(span: Span, text: &str, lines: &mut [Vec<char>]) {
    let count = text.split('\n').count();
    let last = (span.start_line() + count - 1).min(lines.len());
    let tail = text
        .rsplit('\n')
        .next()
        .map_or(0, |part| part.chars().count());
    for number in span.start_line()..=last {
        let line = &mut lines[number - 1];
        let from = if number == span.start_line() {
            span.start_column().saturating_sub(1)
        } else {
            0
        };
        let ends = number == span.start_line() + count - 1;
        let to = if ends { from + tail } else { line.len() };
        let stop = to.min(line.len());
        for slot in line.iter_mut().take(stop).skip(from) {
            *slot = ' ';
        }
    }
}
