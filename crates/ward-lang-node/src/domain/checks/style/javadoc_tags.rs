//! The checks of the block tags of a javadoc comment: the tags it may hold, how a tag continues,
//! the order of its throws and link tags, and how the comment ends.

use super::tree::{COMMENT, is_javadoc, raw_text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// What opens a Javadoc comment and an inline link.
const JAVADOC_OPEN: &str = "/**";
const LINK_OPEN: &str = "{@link";

/// The block tags of JSDoc, of TSDoc and of the type checkers and bundlers that read a doc
/// comment. A tag outside the list is a misspelling or belongs to no tool.
const KNOWN_TAGS: &[&str] = &[
    "abstract", "access", "alias", "alpha", "arg", "argument", "async", "augments", "author",
    "beta", "borrows", "callback", "category", "class", "classdesc", "const", "constant",
    "constructor", "constructs", "copyright", "default", "defaultvalue", "define", "deprecated",
    "desc", "description", "dict", "emits", "enum", "event", "eventproperty", "example",
    "exception", "exports", "expose", "extends", "external", "externs", "file", "fileoverview",
    "final", "fires", "flow", "format", "function", "generator", "global", "hidden",
    "hideconstructor", "host", "ignore", "implements", "import", "inheritdoc", "inner",
    "instance", "interface", "internal", "jsx", "jsxfrag", "jsximportsource", "jsxruntime",
    "kind", "label", "lends", "license", "link", "linkcode", "linkplain", "listens", "member",
    "memberof", "method", "mixes", "mixin", "module", "name", "namespace", "noalias",
    "nocollapse", "nocompile", "nosideeffects", "override", "overload", "overview", "package",
    "packagedocumentation", "param", "polymer", "preserve", "prettier", "private",
    "privateremarks", "prop", "property", "protected", "public", "readonly", "record",
    "remarks", "requires", "return", "returns", "satisfies", "sealed", "see", "since", "static",
    "struct", "suppress", "summary", "template", "this", "throws", "todo", "tutorial", "type",
    "typedef", "typeparam", "unrestricted", "var", "variation", "version", "virtual", "yield",
    "yields", "experimental", "decorator", "docs", "expand", "inline", "typeparamref",
    "defaultvalueof", "refresh", "vitest-environment", "jest-environment", "jest-environment-options",
    "vitest-environment-options", "testing-library", "type-checking", "ts-check", "ts-nocheck",
    "ts-ignore", "ts-expect-error", "lintignore", "noinline", "nosubstitute", "pureorbreakmycode",
    "export", "modifies",
];

/// The tags that belong to a function: its parameters, its result and what it throws.
const FUNCTION_TAGS: [&str; 7] = ["param", "return", "returns", "throws", "exception", "yield", "yields"];

/// One line of a comment: its text without the comment's own delimiters and leading asterisk, and
/// where that text begins.
pub(super) struct Line<'t> {
    index: usize,
    offset: usize,
    column: usize,
    content: &'t str,
}

impl Line<'_> {
    /// The spaces before the first character of the content.
    fn indent(&self) -> usize {
        self.content.chars().take_while(|c| *c == ' ' || *c == '\t').count()
    }

    fn trimmed(&self) -> &str {
        self.content.trim()
    }

    /// The name of the block tag this line opens, when it opens one.
    fn tag(&self) -> Option<&str> {
        let rest = self.trimmed().strip_prefix('@')?;
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        (end > 0).then(|| &rest[..end])
    }
}

/// The lines of a javadoc.
pub(super) fn lines(text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for (index, raw) in text.split('\n').enumerate() {
        let (skip, body) = strip_delimiters(raw, index == 0);
        out.push(Line { index, offset, column: skip, content: body });
        offset += raw.chars().count() + 1;
    }
    out
}

/// The number of characters before the content of `raw`, and the content: the opening `/**` or
/// the leading asterisk are dropped, and so is the closing `*/`.
fn strip_delimiters(raw: &str, first: bool) -> (usize, &str) {
    let blank = raw.len() - raw.trim_start().len();
    let start = if first {
        raw.find(JAVADOC_OPEN).map_or(0, |at| at + JAVADOC_OPEN.len())
    } else if raw[blank..].starts_with('*') && !raw[blank..].starts_with("*/") {
        blank + 1
    } else {
        blank
    };
    let mut body = &raw[start..];
    if let Some(end) = body.find("*/") {
        body = &body[..end];
    }
    let columns = raw[..start].chars().count();
    (columns, body.trim_end_matches('*'))
}

/// The span of `length` characters on `line` of the comment, `column` characters into the content.
fn span_on(comment: &SyntaxNode, line: &Line<'_>, column: usize, length: usize) -> Option<Span> {
    span_raw(comment, line, line.column + column, length)
}

/// The span of `length` characters on `line`, `in_line` characters from the start of the raw line.
fn span_raw(comment: &SyntaxNode, line: &Line<'_>, in_line: usize, length: usize) -> Option<Span> {
    let start_column = if line.index == 0 {
        comment.span.start_column() + in_line
    } else {
        in_line + 1
    };
    let start = comment.span.start_offset() + line.offset + in_line;
    let row = comment.span.start_line() + line.index;
    Span::new(row, start_column, row, start_column + length.max(1), start, start + length.max(1)).ok()
}

fn javadocs<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == COMMENT {
        if is_javadoc(node) {
            found.push(node);
        }
        return;
    }
    for child in &node.children {
        javadocs(child, found);
    }
}

/// Runs `each` on every javadoc of the file and gathers what it reports.
fn over_javadocs(
    root: &SyntaxNode,
    mut each: impl FnMut(&SyntaxNode, &[Line<'_>], &mut Vec<RuleMatch>),
) -> Vec<RuleMatch> {
    let mut comments = Vec::new();
    javadocs(root, &mut comments);
    let mut found = Vec::new();
    for comment in comments {
        let parts = lines(raw_text(comment));
        each(comment, &parts, &mut found);
    }
    found
}

fn report(
    found: &mut Vec<RuleMatch>,
    comment: &SyntaxNode,
    line: &Line<'_>,
    column: usize,
    length: usize,
    message: &str,
) {
    if let Some(span) = span_on(comment, line, column, length) {
        found.push(RuleMatch::at(span, message.to_owned()));
    }
}

/// Reports a javadoc that closes with more than one asterisk before the slash.
#[derive(Debug, Clone)]
pub struct JavadocEndDelimiterCheck {
    message: String,
}

impl JavadocEndDelimiterCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for JavadocEndDelimiterCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut comments = Vec::new();
        javadocs(root, &mut comments);
        comments
            .into_iter()
            .filter(|comment| {
                let text = raw_text(comment);
                // A comment that opens with three asterisks is a banner, not a doc comment.
                !text.starts_with("/***") && text.ends_with("**/") && text.chars().any(|c| c.is_alphanumeric())
            })
            .filter_map(|comment| {
                let text = raw_text(comment);
                let total = text.chars().count();
                let stars = text.chars().rev().skip(1).take_while(|c| *c == '*').count();
                let last = lines(text).pop()?;
                let span = span_raw(comment, &last, total - 1 - stars - last.offset, stars - 1)?;
                Some(RuleMatch::at(span, self.message.clone()))
            })
            .collect()
    }
}

/// Reports each line that continues a block tag with less indentation than the tag's own plus the
/// offset.
#[derive(Debug, Clone)]
pub struct TagContinuationCheck {
    offset: usize,
    message: String,
}

impl TagContinuationCheck {
    /// The check; a continuation line sits `offset` spaces right of its tag.
    #[must_use]
    pub const fn new(offset: usize, message: String) -> Self {
        Self { offset, message }
    }
}

impl RuleCheck for TagContinuationCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        over_javadocs(root, |comment, parts, found| {
            let mut tag_indent: Option<usize> = None;
            let mut fenced = false;
            for line in parts {
                let text = line.trimmed();
                if text.starts_with("```") {
                    fenced = !fenced;
                    continue;
                }
                if let Some(name) = line.tag() {
                    // The body of an example is code and follows its own layout.
                    tag_indent = (name != "example").then(|| line.indent());
                } else if let Some(indent) = tag_indent
                    && !fenced
                    && !text.is_empty()
                    && line.indent() < indent + self.offset
                {
                    report(found, comment, line, line.indent(), text.chars().count(), &self.message);
                }
            }
        })
    }
}

/// The type a `@throws` tag names: the braces of `{Type}` or the first word.
fn thrown(rest: &str) -> String {
    let rest = rest.trim_start();
    let name = rest.strip_prefix('{').map_or_else(
        || rest.split_whitespace().next().unwrap_or(""),
        |inner| inner.split('}').next().unwrap_or(""),
    );
    name.trim().to_owned()
}

/// Reports each `@throws` tag whose type sorts before the type of an earlier one.
#[derive(Debug, Clone)]
pub struct ThrowsOrderCheck {
    message: String,
}

impl ThrowsOrderCheck {
    /// The check with the message of each finding; `{value}` is the type.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for ThrowsOrderCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        over_javadocs(root, |comment, parts, found| {
            let mut latest = String::new();
            for line in parts {
                let Some(tag) = line.tag().filter(|tag| matches!(*tag, "throws" | "exception")) else {
                    continue;
                };
                let name = thrown(&line.trimmed()[tag.len() + 1..]);
                if name.is_empty() {
                    continue;
                }
                if name < latest {
                    let message = self.message.replace("{value}", &name);
                    report(found, comment, line, line.indent(), line.trimmed().chars().count(), &message);
                } else {
                    latest = name;
                }
            }
        })
    }
}

/// Reports each block tag that no tool of the JavaScript world knows.
#[derive(Debug, Clone)]
pub struct IllegalTagCheck {
    message: String,
}

impl IllegalTagCheck {
    /// The check with the message of each finding; `{value}` is the tag.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for IllegalTagCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        over_javadocs(root, |comment, parts, found| {
            let mut fenced = false;
            for line in parts {
                if line.trimmed().starts_with("```") {
                    fenced = !fenced;
                }
                let Some(tag) = line.tag().filter(|_| !fenced) else {
                    continue;
                };
                if !KNOWN_TAGS.contains(&tag.to_ascii_lowercase().as_str()) {
                    let message = self.message.replace("{value}", &format!("@{tag}"));
                    report(found, comment, line, line.indent(), tag.chars().count() + 1, &message);
                }
            }
        })
    }
}

/// Reports an inline link tag whose target an earlier link of the same comment already names.
#[derive(Debug, Clone)]
pub struct LinkFirstOccurrenceCheck {
    message: String,
}

impl LinkFirstOccurrenceCheck {
    /// The check with the message of each finding; `{value}` is the target.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The targets of the inline links of one line, with the column of each.
fn link_targets(content: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = content[from..].find(LINK_OPEN) {
        let start = from + at;
        let rest = &content[start + LINK_OPEN.len()..];
        let rest = rest.trim_start_matches(|c: char| c.is_alphabetic());
        let target: String = rest
            .trim_start()
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '}' && *c != '|')
            .collect();
        if !target.is_empty() {
            found.push((content[..start].chars().count(), target));
        }
        from = start + LINK_OPEN.len();
    }
    found
}

impl RuleCheck for LinkFirstOccurrenceCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        over_javadocs(root, |comment, parts, found| {
            let mut seen = BTreeSet::new();
            for line in parts {
                for (column, target) in link_targets(line.content) {
                    if !seen.insert(target.clone()) {
                        let message = self.message.replace("{value}", &target);
                        report(found, comment, line, column, LINK_OPEN.len(), &message);
                    }
                }
            }
        })
    }
}

/// The tags of the comment that belong to a function.
pub(super) fn function_tags(comment: &SyntaxNode) -> Vec<(Line<'_>, String)> {
    lines(raw_text(comment))
        .into_iter()
        .filter_map(|line| {
            let tag = line.tag().filter(|tag| FUNCTION_TAGS.contains(tag))?.to_owned();
            Some((line, tag))
        })
        .collect()
}

/// The finding of a function tag at `line` of `comment`.
pub(super) fn tag_match(comment: &SyntaxNode, line: &Line<'_>, tag: &str, message: &str) -> Option<RuleMatch> {
    let span = span_on(comment, line, line.indent(), tag.chars().count() + 1)?;
    Some(RuleMatch::at(span, message.replace("{value}", &format!("@{tag}"))))
}

/// The type parameter names a comment documents with `@template T, U` or `@typeParam T`.
pub(super) fn documented_type_parameters(comment: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    for line in lines(raw_text(comment)) {
        let Some(tag) = line.tag().filter(|tag| matches!(tag.to_ascii_lowercase().as_str(), "template" | "typeparam")) else {
            continue;
        };
        let mut rest = line.trimmed()[tag.len() + 1..].trim_start();
        if rest.starts_with('{') {
            rest = rest.split_once('}').map_or("", |(_, after)| after.trim_start());
        }
        loop {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
            if name.is_empty() {
                break;
            }
            names.push(name.clone());
            let after = rest[name.len()..].trim_start();
            match after.strip_prefix(',') {
                Some(next) => rest = next.trim_start(),
                None => break,
            }
        }
    }
    names
}
