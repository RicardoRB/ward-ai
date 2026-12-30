//! Checks on the block tags and text of Javadoc comments.
use ward_analysis_engine::domain::regex::Builtin;
use super::javadoc_regions::{Kind, Region, regions};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{
    Visit, first_descendant, leaf_text, leaves, text, visits,
};

/// The text that opens a documentation comment.
pub(super) const COMMENT_OPENING: &str = "/**";

const OPEN: &str = "/**";
const CLOSE: &str = "*/";
const COMMENT: &str = "comment";
pub(super) const MODIFIER_KINDS: [&str; 4] = [
    "modifier",
    "classOrInterfaceModifier",
    "variableModifier",
    "annotation",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

pub(super) fn comment_text(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

/// Whether a node is a Javadoc comment.
#[must_use]
pub fn is_javadoc(node: &SyntaxNode) -> bool {
    let written = comment_text(node);
    node.kind == COMMENT && written.starts_with(OPEN) && !written.starts_with("/**/")
}

fn span_of(fallback: Span, line: usize, column: usize, length: usize, offset: usize) -> Span {
    Span::new(line, column, line, column + length, offset, offset + length).unwrap_or(fallback)
}

// ---- tags ----

struct Line {
    span: Span,
    indent: usize,
    /// Whether the line starts inside preformatted text, whose spaces show as written.
    preformatted: bool,
}

pub(super) struct Tag {
    pub(super) name: String,
    pub(super) span: Span,
    pub(super) description: String,
    continuation: Vec<Line>,
}

struct Builder<'a> {
    comment: &'a SyntaxNode,
    tags: Vec<Tag>,
    continuation: Vec<Line>,
    regions: Vec<Region>,
    open: bool,
    fenced: bool,
    name: String,
    span: Span,
    description: String,
}

fn skip_spaces(row: &[char], from: usize, end: usize) -> usize {
    let mut position = from;
    while position < end && row[position].is_whitespace() {
        position += 1;
    }
    position
}

impl<'a> Builder<'a> {
    fn new(comment: &'a SyntaxNode) -> Self {
        Self {
            comment,
            tags: Vec::new(),
            continuation: Vec::new(),
            regions: regions(&comment_text(comment).chars().collect::<Vec<_>>()),
            open: false,
            fenced: false,
            name: String::new(),
            span: comment.span,
            description: String::new(),
        }
    }

    fn inside_fence(&mut self, written: &str) -> bool {
        if written.starts_with("```") {
            self.fenced = !self.fenced;
            return true;
        }
        self.fenced
    }

    fn row(&mut self, index: usize, row: &[char], row_start: usize) {
        let close = CLOSE.chars().count();
        let end = if row.ends_with(&['*', '/']) {
            row.len() - close
        } else {
            row.len()
        };
        let from = (if index == 0 { OPEN.len() } else { 0 }).min(end);
        let lead = skip_spaces(row, from, end);
        let asterisk = index > 0 && lead < end && row[lead] == '*';
        let star = if asterisk { lead + 1 } else { lead };
        let content = skip_spaces(row, star, end);
        let written: String = row[content..end]
            .iter()
            .collect::<String>()
            .trim()
            .to_owned();
        if written.is_empty() || self.inside_fence(&written) {
            return;
        }
        let span = self.comment.span;
        let offset = span.start_offset() + row_start + content;
        let line = span.start_line() + index;
        let column = if index == 0 {
            span.start_column() + content
        } else {
            content + 1
        };
        if written.starts_with('@') && !self.read_as_text(row_start) {
            self.finish();
            self.start_tag(&written, line, column, offset);
        } else if self.open {
            let at = span_of(span, line, column, 1, offset);
            let preformatted = self
                .regions
                .iter()
                .any(|r| matches!(r.kind, Kind::Literal | Kind::Preformatted) && r.holds(row_start));
            self.continuation.push(Line {
                span: at,
                indent: content - star,
                preformatted,
            });
        }
    }

    /// Whether an at sign that opens the row at `row_start` is inside an inline tag or an HTML
    /// comment, where Javadoc reads it as text.
    fn read_as_text(&self, row_start: usize) -> bool {
        self.regions
            .iter()
            .any(|r| r.kind != Kind::Preformatted && r.holds(row_start))
    }

    fn start_tag(&mut self, written: &str, line: usize, column: usize, offset: usize) {
        let space = written.find(' ');
        self.open = true;
        self.name = space.map_or(written, |at| &written[..at]).to_owned();
        self.description = space.map_or("", |at| written[at..].trim()).to_owned();
        self.span = span_of(
            self.comment.span,
            line,
            column,
            self.name.chars().count(),
            offset,
        );
    }

    fn finish(&mut self) {
        if self.open {
            self.tags.push(Tag {
                name: self.name.clone(),
                span: self.span,
                description: self.description.clone(),
                continuation: std::mem::take(&mut self.continuation),
            });
            self.open = false;
        }
    }
}

pub(super) fn tags_of(comment: &SyntaxNode) -> Vec<Tag> {
    let mut builder = Builder::new(comment);
    let mut row_start = 0;
    for (index, row) in comment_text(comment).split('\n').enumerate() {
        let chars: Vec<char> = row.chars().collect();
        builder.row(index, &chars, row_start);
        row_start += chars.len() + 1;
    }
    builder.finish();
    builder.tags
}

// ---- rows ----

pub(super) struct Row {
    pub(super) text: String,
    pub(super) index: usize,
    line: usize,
    column: usize,
    offset: usize,
}

impl Row {
    pub(super) fn at(&self, position: usize, fallback: Span) -> Span {
        span_of(
            fallback,
            self.line,
            self.column + position,
            1,
            self.offset + position,
        )
    }

    /// Where the row starts, in characters from the start of the comment.
    pub(super) fn offset_in(&self, comment: Span) -> usize {
        self.offset - comment.start_offset()
    }

    pub(super) fn lead(&self) -> usize {
        self.text.chars().take_while(|c| c.is_whitespace()).count()
    }

    pub(super) fn content(&self) -> String {
        let mut body = if self.index == 0 && self.text.starts_with(OPEN) {
            &self.text[OPEN.len()..]
        } else {
            &self.text
        };
        body = body.trim();
        if let Some(stripped) = body.strip_suffix(CLOSE) {
            body = stripped.trim();
        }
        while self.index > 0 && body.starts_with('*') {
            body = body[1..].trim();
        }
        // More asterisks after the opening delimiter are decoration, not text.
        if self.index == 0 && body.chars().all(|c| c == '*') {
            body = "";
        }
        body.to_owned()
    }
}

pub(super) fn rows_of(comment: &SyntaxNode) -> Vec<Row> {
    let span = comment.span;
    let mut offset = span.start_offset();
    comment_text(comment)
        .split('\n')
        .enumerate()
        .map(|(index, line)| {
            let row = Row {
                text: line.to_owned(),
                index,
                line: span.start_line() + index,
                column: if index == 0 { span.start_column() } else { 1 },
                offset,
            };
            offset += line.chars().count() + 1;
            row
        })
        .collect()
}

// ---- declarations ----

pub(super) struct Declaration<'a> {
    outer: &'a SyntaxNode,
    parent: Option<&'a SyntaxNode>,
}

fn only_modifiers_before(
    candidate: &SyntaxNode,
    node: &SyntaxNode,
    in_modifier: bool,
    kinds: &BTreeSet<String>,
) -> bool {
    let inside = in_modifier || kinds.contains(candidate.kind.as_str());
    if !candidate.children.is_empty() {
        return candidate
            .children
            .iter()
            .all(|child| only_modifiers_before(child, node, inside, kinds));
    }
    if !candidate.fields.contains_key("text") || candidate.kind == COMMENT {
        return true;
    }
    inside || candidate.span.start_offset() >= node.span.start_offset()
}

impl<'a> Declaration<'a> {
    pub(super) fn of(visit: &Visit<'a>, kinds: &BTreeSet<String>) -> Self {
        let mut chain: Vec<&'a SyntaxNode> = visit.ancestors.clone();
        chain.push(visit.node);
        let mut index = usize::from(chain.len() > 1);
        while index < chain.len() - 1
            && !only_modifiers_before(chain[index], visit.node, false, kinds)
        {
            index += 1;
        }
        Self {
            outer: chain[index],
            parent: index.checked_sub(1).map(|at| chain[at]),
        }
    }

    pub(super) fn previous_sibling(&self) -> Option<&'a SyntaxNode> {
        let children = &self.parent?.children;
        (1..children.len())
            .find(|&i| std::ptr::eq(&children[i], self.outer))
            .map(|i| &children[i - 1])
    }

    pub(super) fn modifiers(&self, node: &SyntaxNode, kinds: &BTreeSet<String>) -> Vec<String> {
        let start = node.span.start_offset();
        let mut texts: Vec<String> = leaves(self.outer)
            .into_iter()
            .take_while(|leaf| leaf.span.start_offset() < start)
            .map(|leaf| leaf_text(leaf).to_owned())
            .collect();
        for child in &node.children {
            if !kinds.contains(child.kind.as_str()) {
                break;
            }
            texts.extend(
                leaves(child)
                    .into_iter()
                    .map(|leaf| leaf_text(leaf).to_owned()),
            );
        }
        texts
    }
}

pub(super) fn kinds_of(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| (*k).to_owned()).collect()
}

pub(super) fn documented_by<'a>(
    visit: &Visit<'a>,
    modifier_kinds: &BTreeSet<String>,
) -> Option<(Declaration<'a>, &'a SyntaxNode)> {
    let declaration = Declaration::of(visit, modifier_kinds);
    let comment = declaration.previous_sibling().filter(|c| is_javadoc(c))?;
    Some((declaration, comment))
}

// ---- checks ----

/// A continuation line of a tag that is indented less than `offset`.
pub fn tag_continuation_indentation(offset: usize) -> FindBoxed {
    Box::new(move |root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| is_javadoc(n))
            .flat_map(tags_of)
            .flat_map(|tag| tag.continuation)
            .filter(|line| !line.preformatted && line.indent < offset)
            .map(|line| Hit::with_limit(line.span, "", offset.to_string()))
            .collect()
    })
}

fn described(tag: &Tag) -> bool {
    if !tag.continuation.is_empty() {
        return true;
    }
    if !["@param", "@throws", "@exception"].contains(&tag.name.as_str()) {
        return !tag.description.is_empty();
    }
    tag.description
        .find(' ')
        .is_some_and(|space| !tag.description[space..].trim().is_empty())
}

/// A listed block tag with no description.
pub fn non_empty_atclause_description(tags: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| is_javadoc(n))
            .flat_map(tags_of)
            .filter(|tag| tags.contains(&tag.name) && !described(tag))
            .map(|tag| Hit::with(tag.span, tag.name))
            .collect()
    })
}

/// A block tag that comes before one it should follow.
pub fn atclause_order(
    kinds: BTreeSet<String>,
    modifier_kinds: BTreeSet<String>,
    order: Vec<String>,
) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| kinds.contains(k)) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else {
                continue;
            };
            let mut previous: Option<usize> = None;
            for tag in tags_of(comment) {
                let Some(index) = order.iter().position(|name| *name == tag.name) else {
                    continue;
                };
                if previous.is_some_and(|p| index < p) {
                    hits.push(Hit::with(tag.span, tag.name));
                }
                previous = Some(index);
            }
        }
        hits
    })
}

pub(super) fn methods(kind: &str) -> bool {
    kind == "methodDeclaration" || kind == "constructorDeclaration"
}

pub(super) fn first_word(description: &str) -> &str {
    description
        .find(' ')
        .map_or(description, |space| &description[..space])
}

pub(super) fn parameter_names(method: &SyntaxNode) -> Vec<String> {
    let bodies = kinds_of(&["block", "methodBody"]);
    first_descendant(method, "formalParameters", &bodies)
        .map(|formals| {
            all_descendants(formals)
                .into_iter()
                .filter(|n| n.kind == "variableDeclaratorId")
                .map(text)
                .collect()
        })
        .unwrap_or_default()
}

/// A `@param` tag for a name the method does not declare.
pub fn invalid_param() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &methods) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else {
                continue;
            };
            let parameters = parameter_names(visit.node);
            for tag in tags_of(comment) {
                let named = first_word(&tag.description).to_owned();
                if tag.name == "@param"
                    && !tag.description.starts_with('<')
                    && !parameters.contains(&named)
                {
                    hits.push(Hit::with(tag.span, named));
                }
            }
        }
        hits
    })
}

fn returns_value(method: &SyntaxNode) -> bool {
    let bodies = kinds_of(&["block", "methodBody"]);
    method.kind == "methodDeclaration"
        && first_descendant(method, "typeTypeOrVoid", &bodies).is_some_and(|t| text(t) != "void")
}

fn method_tag_problems(method: &SyntaxNode, comment: &SyntaxNode) -> Vec<Hit> {
    let skipped = kinds_of(&[
        "typeTypeOrVoid",
        "typeType",
        "typeParameters",
        "formalParameters",
        "annotation",
    ]);
    let name = first_descendant(method, "identifier", &skipped).map_or(method.span, |n| n.span);
    let parameters = parameter_names(method);
    let tags = tags_of(comment);
    let mut documented = Vec::new();
    let mut hits = Vec::new();
    for tag in &tags {
        if tag.name == "@param" && !tag.description.starts_with('<') {
            let parameter = first_word(&tag.description).to_owned();
            if !parameters.contains(&parameter) {
                hits.push(Hit::with(
                    tag.span,
                    format!("unused @param tag for '{parameter}'"),
                ));
            }
            documented.push(parameter);
        }
    }
    for parameter in parameters.iter().filter(|p| !documented.contains(p)) {
        hits.push(Hit::with(
            name,
            format!("missing @param tag for '{parameter}'"),
        ));
    }
    if returns_value(method) && !tags.iter().any(|t| t.name == "@return") {
        hits.push(Hit::with(name, "missing @return tag"));
    }
    hits
}

/// A method whose Javadoc does not document its parameters and result.
pub fn javadoc_method() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &methods) {
            let Some((declaration, comment)) = documented_by(&visit, &modifier_kinds) else {
                continue;
            };
            let inherited = comment_text(comment).contains("{@inheritDoc}");
            if !inherited
                && !declaration
                    .modifiers(visit.node, &modifier_kinds)
                    .iter()
                    .any(|m| m == "Override")
            {
                hits.extend(method_tag_problems(visit.node, comment));
            }
        }
        hits
    })
}

fn summary(comment: &SyntaxNode) -> String {
    let mut collected = String::new();
    let inside = regions(&comment_text(comment).chars().collect::<Vec<_>>());
    for row in rows_of(comment) {
        let content = row.content();
        let start = row.offset_in(comment.span);
        let literal = inside.iter().any(|r| r.kind != Kind::Preformatted && r.holds(start));
        if content.starts_with('@') && !content.starts_with("{@") && !literal {
            break;
        }
        if !content.is_empty() {
            if !collected.is_empty() {
                collected.push(' ');
            }
            collected.push_str(&content);
        }
    }
    collected
}

/// Markup that shows nothing, so a period before it still ends the sentence.
const SENTENCE_END: &str = "\\.(?:</[A-Za-z][A-Za-z0-9]*\\s*>|<(?:br|p|hr)\\s*/?>)*(\\s|$)";

/// The markers of Markdown emphasis that may close right after the period of an emphasised summary.
const EMPHASIS: [&str; 4] = ["**", "__", "*", "_"];

fn ends_emphasised(written: &str) -> bool {
    EMPHASIS.iter().any(|marker| {
        written
            .strip_prefix(marker)
            .is_some_and(|text| text.starts_with(|c: char| c.is_alphanumeric() || c == '`'))
            && written
            .match_indices(&format!(".{marker}"))
            .any(|(at, found)| {
                written[at + found.len()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
            })
    })
}

/// Whether the body of a leading `{@summary}` holds a whole sentence.
fn summary_tag_ends(written: &str, sentence_end: &Builtin) -> bool {
    if !written.starts_with("{@summary") {
        return false;
    }
    let chars: Vec<char> = written.chars().collect();
    regions(&chars).first().is_some_and(|tag| {
        let body: String = chars[..tag.end - 1].iter().collect();
        sentence_end.is_match(body.trim_end())
    })
}

fn summary_problem(written: &str, sentence_end: &Builtin) -> Option<&'static str> {
    if written.starts_with("{@inheritDoc}") || written.starts_with("{@return") {
        None
    } else if written.is_empty() {
        Some("the summary is missing")
    } else if sentence_end.is_match(written)
        || ends_emphasised(written)
        || summary_tag_ends(written, sentence_end)
    {
        None
    } else {
        Some("the first sentence has no ending period")
    }
}

/// A Javadoc whose first sentence is missing or has no ending period.
pub fn summary_javadoc() -> FindBoxed {
    let sentence_end = regex(SENTENCE_END);
    Box::new(move |root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| is_javadoc(n))
            .filter_map(|node| {
                summary_problem(&summary(node), &sentence_end).map(|p| Hit::with(node.span, p))
            })
            .collect()
    })
}

const STANDARD: [&str; 12] = [
    "code",
    "docRoot",
    "index",
    "inheritDoc",
    "link",
    "linkplain",
    "literal",
    "return",
    "snippet",
    "summary",
    "systemProperty",
    "value",
];

const LITERAL_TAGS: [&str; 3] = ["{@code", "{@literal", "{@snippet"];

/// The byte ranges of a row that lie inside a tag whose content is literal text. `open` counts the
/// braces of such a tag that are still open, from the rows before and for the rows after.
fn literal_parts(row: &str, open: &mut usize) -> Vec<std::ops::Range<usize>> {
    let mut parts = Vec::new();
    let mut from = 0;
    for (at, c) in row.char_indices() {
        if *open == 0 {
            let starts = LITERAL_TAGS.iter().any(|tag| {
                row[at..]
                    .strip_prefix(tag)
                    .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
            });
            if starts {
                *open = 1;
                from = at + 1;
            }
        } else if at >= from && c == '{' {
            *open += 1;
        } else if at >= from && c == '}' {
            *open -= 1;
            if *open == 0 {
                parts.push(from..at);
            }
        }
    }
    if *open > 0 {
        parts.push(from..row.len());
    }
    parts
}

/// An inline tag that Javadoc does not define.
pub fn invalid_inline_tag() -> FindBoxed {
    let inline = regex("\\{@(\\w+)");
    Box::new(move |root, _| {
        let mut parents = vec![root];
        parents.extend(all_descendants(root));
        let mut hits = Vec::new();
        for comment in parents
            .into_iter()
            .flat_map(|p| p.children.iter())
            .filter(|c| is_javadoc(c))
        {
            // The braces still open in a `{@code ...}`, whose content is literal text. A tag that
            // the comment never closes is not one, so nothing after it is left out.
            let mut unclosed = 0_usize;
            for row in rows_of(comment) {
                literal_parts(&row.text, &mut unclosed);
            }
            let mut literal = 0_usize;
            for row in rows_of(comment) {
                let mut written = literal_parts(&row.text, &mut literal);
                if unclosed > 0 {
                    written.clear();
                }
                for found in inline.captures_all(&row.text) {
                    let Some((start, _)) = found.range(0) else {
                        continue;
                    };
                    let inside = written.iter().any(|part| part.contains(&start));
                    if !inside && !STANDARD.contains(&found.text(1)) {
                        hits.push(Hit::with(
                            row.at(start, comment.span),
                            found.text(1).to_owned(),
                        ));
                    }
                }
            }
        }
        hits
    })
}

const DECLARATIONS: [&str; 8] = [
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "typeDeclaration",
    "packageDeclaration",
    "enumConstant",
    "enumConstants",
    "annotationTypeElementDeclaration",
    "compactConstructorDeclaration",
];

fn precedes_declaration(siblings: &[SyntaxNode], comment: usize) -> bool {
    siblings[comment + 1..]
        .iter()
        .find(|next| next.kind != COMMENT)
        .is_some_and(|next| DECLARATIONS.contains(&next.kind.as_str()))
}

/// A Javadoc that is not followed by a declaration.
pub fn invalid_javadoc_position() -> FindBoxed {
    Box::new(|root, _| {
        let mut parents = vec![root];
        parents.extend(all_descendants(root));
        let mut hits = Vec::new();
        for parent in parents {
            for (index, child) in parent.children.iter().enumerate() {
                if is_javadoc(child) && !precedes_declaration(&parent.children, index) {
                    hits.push(Hit::at(child.span));
                }
            }
        }
        hits
    })
}
