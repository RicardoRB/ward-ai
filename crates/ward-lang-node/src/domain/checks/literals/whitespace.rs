//! The check of irregular whitespace.

use super::{all_leaves, char_span, leaf_text};
use crate::domain::flags::Flags;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const STRING: &str = "StringLiteral";
const REGEX: &str = "RegularExpressionLiteral";
const COMMENT: &str = "comment";
const JSX_TEXT: &str = "JsxText";
const ATOM: &str = "TemplateStringAtom";
const ESCAPE_ATOM: &str = "TemplateStringEscapeAtom";
const LINE_SEPARATOR: char = '\u{2028}';
const PARAGRAPH_SEPARATOR: char = '\u{2029}';

/// Whether `c` is whitespace that a run of irregular whitespace is made of.
fn in_run(c: char) -> bool {
    matches!(
        c,
        '\u{c}' | '\u{b}' | '\u{85}' | '\u{feff}' | '\u{a0}' | '\u{1680}' | '\u{180e}' | '\u{2000}'
            ..='\u{200b}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// Whether `c` is irregular whitespace, a line or paragraph separator included.
fn irregular(c: char) -> bool {
    in_run(c) || c == LINE_SEPARATOR || c == PARAGRAPH_SEPARATOR
}

fn has_irregular(text: &str) -> bool {
    text.chars().any(irregular)
}

/// Which kinds of text a finding may be dropped in.
#[derive(Debug, Clone, Copy, Default)]
pub struct Skips(Flags);

impl Skips {
    /// Comments.
    pub const COMMENTS: u16 = 1;
    /// JSX text.
    pub const JSX_TEXT: u16 = 2;
    /// Regular expression literals.
    pub const REGEXPS: u16 = 4;
    /// String literals.
    pub const STRINGS: u16 = 8;
    /// Template literals.
    pub const TEMPLATES: u16 = 16;

    /// The kinds of text that are skipped.
    #[must_use]
    pub const fn new(flags: Flags) -> Self {
        Self(flags)
    }

    const fn has(self, flag: u16) -> bool {
        self.0.has(flag)
    }
}

/// A finding: its line, and its column counted from zero, as ESLint reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    line: usize,
    column: usize,
}

/// A range in ESLint's coordinates: lines from one, columns from zero, end exclusive.
#[derive(Debug, Clone, Copy)]
struct Range {
    start_line: usize,
    start_column: usize,
    end_line: usize,
    end_column: usize,
}

impl Range {
    /// The range from the start of the first span to the end of the last one.
    const fn of(first: Span, last: Span) -> Self {
        Self {
            start_line: first.start_line(),
            start_column: first.start_column() - 1,
            end_line: last.end_line(),
            end_column: last.end_column() - 1,
        }
    }

    const fn keeps(&self, finding: Finding) -> bool {
        finding.line < self.start_line
            || finding.line == self.start_line && finding.column < self.start_column
            || finding.line == self.end_line && finding.column >= self.end_column
            || finding.line > self.end_line
    }
}

/// The lines of a source text: their characters, the offset where each starts, and the break
/// that ends each but the last.
struct Lines {
    text: Vec<Vec<char>>,
    starts: Vec<usize>,
    breaks: Vec<char>,
}

impl Lines {
    /// Splits the source at its line breaks, keeping each break and the offset of each line.
    fn of(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let mut lines = Self {
            text: Vec::new(),
            starts: Vec::new(),
            breaks: Vec::new(),
        };
        let mut start = 0;
        let mut index = 0;
        while index < chars.len() {
            let c = chars[index];
            if !matches!(c, '\n' | '\r' | LINE_SEPARATOR | PARAGRAPH_SEPARATOR) {
                index += 1;
                continue;
            }
            lines.text.push(chars[start..index].to_vec());
            lines.starts.push(start);
            lines.breaks.push(c);
            let width = if c == '\r' && chars.get(index + 1) == Some(&'\n') {
                2
            } else {
                1
            };
            index += width;
            start = index;
        }
        lines.text.push(chars[start..].to_vec());
        lines.starts.push(start);
        lines
    }
}

/// Reports a run of whitespace that is neither a tab nor a space, like ESLint
/// `no-irregular-whitespace`. A finding is placed just after its run's start, and a finding
/// inside a string, regular expression, template, comment or JSX text is dropped when that kind
/// is skipped.
#[derive(Debug, Clone)]
pub struct IrregularWhitespaceCheck {
    skips: Skips,
    message: String,
}

impl IrregularWhitespaceCheck {
    /// The check.
    #[must_use]
    pub const fn new(skips: Skips, message: String) -> Self {
        Self { skips, message }
    }

    fn ignored_ranges(&self, root: &SyntaxNode) -> Vec<Range> {
        let mut ranges = Vec::new();
        let mut run: Vec<&SyntaxNode> = Vec::new();
        for leaf in all_leaves(root) {
            if leaf.kind == ATOM || leaf.kind == ESCAPE_ATOM {
                run.push(leaf);
                continue;
            }
            self.add_template_range(&run, &mut ranges);
            run.clear();
            if self.skipped_kind(&leaf.kind) && has_irregular(&leaf_text(leaf)) {
                ranges.push(Range::of(leaf.span, leaf.span));
            }
        }
        self.add_template_range(&run, &mut ranges);
        ranges
    }

    /// A run of template atoms is one template element, which is skipped when it is irregular.
    fn add_template_range(&self, atoms: &[&SyntaxNode], ranges: &mut Vec<Range>) {
        let (Some(first), Some(last)) = (atoms.first(), atoms.last()) else {
            return;
        };
        if self.skips.has(Skips::TEMPLATES) && atoms.iter().any(|atom| has_irregular(&leaf_text(atom))) {
            ranges.push(Range::of(first.span, last.span));
        }
    }

    /// Whether a skip option may drop a finding in the text of a leaf of `kind`.
    fn skipped_kind(&self, kind: &str) -> bool {
        match kind {
            STRING => self.skips.has(Skips::STRINGS),
            REGEX => self.skips.has(Skips::REGEXPS),
            COMMENT => self.skips.has(Skips::COMMENTS),
            JSX_TEXT => self.skips.has(Skips::JSX_TEXT),
            _ => false,
        }
    }
}

/// The start of every run of irregular whitespace, on each line.
fn runs(lines: &Lines) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (index, text) in lines.text.iter().enumerate() {
        for column in 0..text.len() {
            if in_run(text[column]) && (column == 0 || !in_run(text[column - 1])) {
                findings.push(Finding {
                    line: index + 1,
                    column,
                });
            }
        }
    }
    findings
}

/// A line or paragraph separator is reported at the end of the line it ends.
fn terminators(lines: &Lines) -> Vec<Finding> {
    lines
        .breaks
        .iter()
        .enumerate()
        .filter(|(_, separator)| matches!(**separator, LINE_SEPARATOR | PARAGRAPH_SEPARATOR))
        .map(|(index, _)| Finding {
            line: index + 1,
            column: lines.text[index].len(),
        })
        .collect()
}

impl RuleCheck for IrregularWhitespaceCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source = unit.text();
        if !has_irregular(source) {
            return Vec::new();
        }
        let lines = Lines::of(source);
        let mut findings = runs(&lines);
        findings.extend(terminators(&lines));
        let ignored = self.ignored_ranges(root);
        findings.retain(|finding| ignored.iter().all(|range| range.keeps(*finding)));
        findings.sort();
        findings
            .into_iter()
            .filter_map(|finding| {
                let offset = lines.starts[finding.line - 1] + finding.column;
                char_span(finding.line, finding.column + 1, offset)
            })
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}
