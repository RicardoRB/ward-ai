//! Builds the document of one Kotlin parse, as `KotlinLayout` does. Every gap between two
//! significant tokens is kept as a break or a space, never removed, so line breaks that Kotlin reads
//! stay where they are. Argument and parameter lists are the only place where a break may be added:
//! they form a group that breaks one item per line, with the continuation indent, when it does not
//! fit.

use super::tokens::{self, Spacing};
use crate::infrastructure::kotlin::format_parse::{Item, KotlinParse};
use ward_analysis_engine::domain::format::Document;

const OUTER_CONTRIBUTION: usize = 1;
const NO_END: usize = usize::MAX;

/// An open bracket or continuation: the levels it adds, whether it is an argument list group, and
/// the start of the last token it covers (a bracket covers until it closes).
struct Opener {
    contribution: usize,
    group: bool,
    until: usize,
}

/// The layout of one parse.
pub(super) struct Layout<'a> {
    parse: &'a KotlinParse,
    max_blank_lines: usize,
    continuation_levels: usize,
    lists: Vec<Vec<Document>>,
    openers: Vec<Opener>,
    level: usize,
    before: Option<&'a Item>,
}

// Building the layout.
impl<'a> Layout<'a> {
    /// A layout for `parse` that keeps at most `max_blank_lines` blank lines in a row and indents a
    /// continuation by `continuation_levels`.
    pub(super) fn new(
        parse: &'a KotlinParse,
        max_blank_lines: usize,
        continuation_levels: usize,
    ) -> Self {
        Self {
            parse,
            max_blank_lines,
            continuation_levels,
            lists: vec![Vec::new()],
            openers: Vec::new(),
            level: 0,
            before: None,
        }
    }

    /// The document, ending with a line break when it has any token.
    pub(super) fn build(mut self) -> Document {
        let items = &self.parse.items;
        for (i, item) in items.iter().enumerate() {
            self.before = if i < 2 { None } else { Some(&items[i - 2]) };
            let prev = if i == 0 { None } else { Some(&items[i - 1]) };
            self.place(prev, item);
        }
        if !items.is_empty() {
            self.top().push(Document::hard_line());
        }
        let parts = self.lists.pop().unwrap_or_default();
        Document::concat(parts)
    }

    fn top(&mut self) -> &mut Vec<Document> {
        if self.lists.is_empty() {
            self.lists.push(Vec::new());
        }
        let last = self.lists.len() - 1;
        &mut self.lists[last]
    }

    fn text(&self, item: &Item) -> String {
        self.parse.text(item).replace("\r\n", "\n")
    }

    fn gap(&self, prev: &Item, next: &Item) -> String {
        tokens::gap(&self.parse.chars, prev, next)
    }

    fn place(&mut self, prev: Option<&'a Item>, token: &'a Item) {
        self.expire_continuations(token.start);
        if let Some(prev) = prev {
            self.start_continuation(prev, token);
        }
        if tokens::is_closer(token) && !self.openers.is_empty() {
            self.close_bracket(prev, token);
            return;
        }
        let group = self.openers.last().is_some_and(|o| o.group);
        self.separate(prev, token, self.level, group);
        let text = self.text(token);
        self.top().push(Document::text(text));
        if tokens::is_opener(token) {
            self.open_bracket(token);
        }
    }
}

// Continuations and brackets.
impl<'a> Layout<'a> {
    /// Ends the continuations whose expression ended before this token.
    fn expire_continuations(&mut self, start: usize) {
        while self.openers.last().is_some_and(|o| o.until < start) {
            let opener = self.openers.pop().map_or(0, |o| o.contribution);
            self.level -= opener;
        }
    }

    fn start_continuation(&mut self, prev: &Item, token: &Item) {
        let Some(&end) = self.parse.continuations.get(&prev.start) else {
            return;
        };
        if !self.gap(prev, token).contains('\n') {
            return;
        }
        self.openers.push(Opener {
            contribution: self.continuation_levels,
            group: false,
            until: end,
        });
        self.level += self.continuation_levels;
    }

    fn close_bracket(&mut self, prev: Option<&Item>, token: &Item) {
        let Some(top) = self.openers.pop() else {
            return;
        };
        self.level -= top.contribution;
        if prev.is_some() {
            self.separate(prev, token, self.level, top.group);
        }
        if top.group {
            let body = self.lists.pop().unwrap_or_default();
            self.top().push(Document::group(Document::concat(body)));
        }
        let text = self.text(token);
        self.top().push(Document::text(text));
    }

    fn open_bracket(&mut self, token: &Item) {
        let group = self.parse.argument_lists.contains(&token.start);
        let contribution = if group {
            self.continuation_levels
        } else {
            OUTER_CONTRIBUTION
        };
        self.openers.push(Opener {
            contribution,
            group,
            until: NO_END,
        });
        self.level += contribution;
        if group {
            self.lists.push(Vec::new());
        }
    }
}

// Separating tokens.
impl<'a> Layout<'a> {
    fn separate(&mut self, prev: Option<&Item>, next: &Item, depth: usize, group: bool) {
        let Some(prev) = prev else {
            return;
        };
        if tokens::is_verbatim(prev, next) {
            let gap = self.gap(prev, next);
            if !gap.is_empty() {
                self.top().push(Document::text(gap));
            }
        } else if group {
            self.separate_in_arguments(prev, next, depth);
        } else {
            self.separate_normally(prev, next, depth);
        }
    }

    /// Breaks inside an argument list: after its parenthesis and after each comma, and before its
    /// closing parenthesis, so that the group can break one item per line. Other gaps keep their
    /// newline as a space, which Kotlin accepts inside parentheses.
    fn separate_in_arguments(&mut self, prev: &Item, next: &Item, depth: usize) {
        if tokens::is_line_comment(prev, &self.parse.text(prev)) {
            self.top().push(at(depth, Document::hard_line()));
        } else if tokens::is_opener(prev) || tokens::is_comma(prev) || tokens::is_closer(next) {
            if tokens::is_opener(prev) && tokens::is_closer(next) {
                return;
            }
            let flat = tokens::is_comma(prev) && !tokens::is_closer(next);
            let line = if flat {
                Document::line()
            } else {
                Document::soft_line()
            };
            self.top().push(at(depth, line));
        } else {
            self.add_spacing(prev, next);
        }
    }

    fn separate_normally(&mut self, prev: &Item, next: &Item, depth: usize) {
        let newlines = self.gap(prev, next).matches('\n').count();
        if newlines == 0 {
            self.add_spacing(prev, next);
            return;
        }
        let blank_lines = (newlines - 1).min(self.max_blank_lines);
        for _ in 0..blank_lines {
            self.top().push(Document::hard_line());
        }
        self.top().push(at(depth, Document::hard_line()));
    }

    /// Adds the space the token pair asks for; a kept space is one space, and no gap stays none.
    fn add_spacing(&mut self, prev: &Item, next: &Item) {
        let spacing = if self.parse.super_colons.contains(&next.start) {
            Spacing::Space
        } else {
            tokens::spacing(self.before, prev, next)
        };
        let kept = spacing == Spacing::Keep && !self.gap(prev, next).is_empty();
        if spacing == Spacing::Space || kept {
            self.top().push(Document::text(" "));
        }
    }
}

/// Wraps a line in one indent per level, so that its break prints at that depth.
fn at(depth: usize, line: Document) -> Document {
    (0..depth).fold(line, |indented, _| Document::indent(indented))
}
