//! Lays out the tokens of a C# source (`CSharpLayout`, `CSharpBraces`, `CSharpIndent`): each token
//! keeps its line, a line starts at the depth of the open braces plus the extra levels of its
//! token, a multi-line block's braces stand on their own lines, and on one line the spacing rules
//! decide between a space, none, or the gap the source had.

use super::parse::Item;
use super::spacing::{Kind, Spacing};
use ward_analysis_engine::domain::format::Document;

const CHAINED: &[&str] = &["else", "catch", "finally"];

pub(super) struct Layout<'a> {
    items: &'a [Item],
    source: &'a str,
    /// The braces open before each item.
    open: Vec<usize>,
    /// Whether each brace's block spans more than one line.
    multi_line: Vec<bool>,
    out: Vec<Document>,
}

// Building the layout.
impl<'a> Layout<'a> {
    pub(super) fn new(items: &'a [Item], source: &'a str) -> Self {
        let mut open = vec![0; items.len() + 1];
        let mut multi_line = vec![false; items.len()];
        let mut stack = Vec::new();
        for i in 0..items.len() {
            open[i + 1] = open[i];
            if is_brace(&items[i], "{") {
                stack.push(i);
                open[i + 1] += 1;
            } else if is_brace(&items[i], "}")
                && let Some(opening) = stack.pop()
            {
                let spans = items[opening].line != items[i].line;
                multi_line[opening] = spans;
                multi_line[i] = spans;
                open[i + 1] -= 1;
            }
        }
        Self {
            items,
            source,
            open,
            multi_line,
            out: Vec::new(),
        }
    }

    pub(super) fn build(mut self) -> Document {
        for i in 0..self.items.len() {
            self.separate(i);
            self.out.push(Document::text(self.items[i].text.clone()));
        }
        self.trailing();
        Document::concat(self.out)
    }

    fn gap(&self, from: usize, to: usize) -> String {
        if to <= from { String::new() } else { self.source[from..to].replace("\r\n", "\n") }
    }

    fn separate(&mut self, index: usize) {
        let token = &self.items[index];
        if index == 0 {
            let gap = self.gap(0, token.start);
            self.leading(&gap);
            return;
        }
        let prev = &self.items[index - 1];
        let gap = self.gap(prev.end, token.start);
        if prev.string.is_some() && prev.string == token.string {
            self.out.push(Document::text(gap));
        } else if gap.contains('\n') || self.must_break(index) {
            self.lines(&gap, index);
        } else {
            self.spacing(index, &gap);
        }
    }

    /// The directive lines before the first token, each on its own line, and the blank lines
    /// between them.
    fn leading(&mut self, gap: &str) {
        let parts: Vec<&str> = gap.split('\n').collect();
        let mut seen = false;
        for part in &parts[..parts.len() - 1] {
            let line = trim(part);
            if line.starts_with('#') {
                self.out.push(Document::text(line));
                self.out.push(Document::hard_line());
                seen = true;
            } else if seen {
                self.out.push(Document::hard_line());
            }
        }
    }

    /// The blank lines and directive lines of a gap, then the break before the token.
    fn lines(&mut self, gap: &str, index: usize) {
        let parts: Vec<&str> = gap.split('\n').collect();
        for part in parts.iter().take(parts.len() - 1).skip(1) {
            let line = trim(part);
            if line.starts_with('#') {
                let depth = self.directive_depth(line, index);
                self.out.push(at(depth, Document::hard_line()));
                self.out.push(Document::text(line));
            } else {
                self.out.push(Document::hard_line());
            }
        }
        let depth = self.depth(index);
        self.out.push(at(depth, Document::hard_line()));
    }
}

// Spacing and depth.
impl<'a> Layout<'a> {
    fn spacing(&mut self, index: usize, gap: &str) {
        let prev = &self.items[index - 1];
        let token = &self.items[index];
        let kind = if prev.comment || token.comment {
            Kind::Keep
        } else {
            Spacing {
                prev: &prev.text,
                prev_role: prev.role,
                next: &token.text,
                next_role: token.role,
            }
            .kind()
        };
        let kept = kind == Kind::Keep && !gap.is_empty();
        if kind == Kind::Space || kept || token.comment {
            self.out.push(Document::text(" "));
        }
    }

    /// The directive lines after the last token, then the final line break.
    fn trailing(&mut self) {
        let Some(last) = self.items.last() else {
            return;
        };
        let gap = self.gap(last.end, self.source.len());
        for part in gap.split('\n').skip(1) {
            let line = trim(part);
            if line.starts_with('#') {
                let depth = self.directive_depth(line, self.items.len());
                self.out.push(at(depth, Document::hard_line()));
                self.out.push(Document::text(line));
            }
        }
        self.out.push(Document::hard_line());
    }

    fn must_break(&self, index: usize) -> bool {
        let item = &self.items[index];
        if is_brace(item, "{") {
            return self.multi_line[index] && item.role != super::roles::Role::ArrayBrace;
        }
        CHAINED.contains(&item.text.as_str())
            && is_brace(&self.items[index - 1], "}")
            && self.multi_line[index - 1]
    }

    fn depth(&self, index: usize) -> usize {
        let closing = usize::from(is_brace(&self.items[index], "}"));
        self.content_depth(index).saturating_sub(closing)
    }

    fn directive_depth(&self, line: &str, index: usize) -> usize {
        if line.starts_with("#region") || line.starts_with("#endregion") {
            self.content_depth(index)
        } else {
            0
        }
    }

    fn content_depth(&self, index: usize) -> usize {
        self.open[index] + self.items.get(index).map_or(0, |item| item.extra)
    }
}

fn is_brace(item: &Item, brace: &str) -> bool {
    item.string.is_none() && !item.comment && item.text == brace
}

fn at(depth: usize, line: Document) -> Document {
    (0..depth).fold(line, |inner, _| Document::indent(inner))
}

/// The line without the leading and trailing characters up to a space, as Java's `trim` does.
fn trim(line: &str) -> &str {
    line.trim_matches(|c: char| c <= ' ')
}
