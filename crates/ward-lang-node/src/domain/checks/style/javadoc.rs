//! The checks of javadoc comments, ports of Checkstyle's JavadocLeadingAsteriskAlign,
//! InvalidJavadocPosition and MissingJavadocType.

use super::tree::{COMMENT, JAVADOC, first_leaf, is_javadoc, is_nonempty, raw_text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The keywords that may sit between a javadoc and the declaration it documents.
pub(super) const MODIFIERS: [&str; 10] = [
    "export",
    "default",
    "declare",
    "abstract",
    "async",
    "static",
    "public",
    "private",
    "protected",
    "readonly",
];

/// Reports each line of a javadoc comment whose leading asterisk is not one column right of the
/// opening slash, at that asterisk.
#[derive(Debug, Clone)]
pub struct JavadocAlignCheck {
    message: String,
}

impl JavadocAlignCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn misaligned(&self, comment: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        let text = raw_text(comment);
        if !text.starts_with(JAVADOC) || !text.contains('\n') {
            return;
        }
        let span = comment.span;
        let mut line_start = 0;
        for (index, line) in text.split('\n').enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let star = chars.iter().position(|c| *c == '*');
            if let Some(star) = star {
                let blank = chars[..star].iter().all(|c| c.is_whitespace());
                if index > 0 && blank && star != span.start_column() {
                    found.extend(self.at(span, index, line_start + star, star));
                }
            }
            line_start += chars.len() + 1;
        }
    }

    fn at(
        &self,
        comment: Span,
        line_index: usize,
        offset: usize,
        column: usize,
    ) -> Option<RuleMatch> {
        let line = comment.start_line() + line_index;
        let start = comment.start_offset() + offset;
        let span = Span::new(line, column + 1, line, column + 1, start, start + 1).ok()?;
        Some(RuleMatch::at(span, self.message.clone()))
    }

    fn collect(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if node.kind == COMMENT {
            self.misaligned(node, found);
        }
        for child in &node.children {
            self.collect(child, found);
        }
    }
}

impl RuleCheck for JavadocAlignCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.collect(root, &mut found);
        found
    }
}

/// The kinds whose comments are never a declaration's javadoc.
const BODIES: [&str; 3] = ["functionBody", "block", "statementList"];
/// The kinds a javadoc may document: the declarations and the parameters and export or import
/// specifiers that TypeScript attaches a doc comment to.
const DECLARATIONS: [&str; 19] = [
    "classDeclaration",
    "functionDeclaration",
    "interfaceDeclaration",
    "typeAliasDeclaration",
    "enumDeclaration",
    "namespaceDeclaration",
    "exportStatement",
    "variableStatement",
    "constructorDeclaration",
    "methodDefinition",
    "propertyMemberDeclaration",
    "typeMember",
    "propertyAssignment",
    "fieldDefinition",
    "formalParameterArg",
    "requiredParameter",
    "optionalParameter",
    "exportAliasName",
    "importAliasName",
];

/// Whether `node` is a statement `target.name = function () {}` (or an arrow function), which
/// declares a method the way `app.handle = function handle() {}` does.
fn assigns_function(node: &SyntaxNode) -> bool {
    node.kind == "expressionStatement"
        && node
            .children
            .iter()
            .filter(|child| child.kind == "expressionSequence")
            .filter_map(|sequence| sequence.children.first())
            .any(|assignment| {
                matches!(assignment.children.as_slice(), [_, equals, value]
                    if equals.kind == "'='" && value.children.first().is_some_and(|function| function.kind == "anonymousFunction"))
            })
}

/// Whether the javadoc is a typing annotation (`@type {T}`), which sits above any statement or
/// expression it types, not above a declaration.
fn is_type_annotation(javadoc: &SyntaxNode) -> bool {
    raw_text(javadoc).contains("@type")
}

/// Reports each javadoc comment whose next token, after leading modifiers, does not start a
/// declaration. A javadoc outside a body before a statement that is no declaration (a call, a plain assignment) is `low` when the
/// rule asks for it: JavaScript code documents helper calls and exports that way.
#[derive(Debug, Clone)]
pub struct JavadocPositionCheck {
    message: String,
    low_outside_body: bool,
}

/// What the position check gathers: the javadocs with whether they sit in a body, the tokens in
/// source order, and the start offset of each declaration.
#[derive(Default)]
struct Positions<'t> {
    javadocs: Vec<(&'t SyntaxNode, bool)>,
    tokens: Vec<&'t SyntaxNode>,
    declarations: BTreeSet<usize>,
}

impl<'t> Positions<'t> {
    fn collect(&mut self, node: &'t SyntaxNode, in_body: bool) {
        if is_javadoc(node) {
            self.javadocs.push((node, in_body));
            return;
        }
        if DECLARATIONS.contains(&node.kind.as_str()) || assigns_function(node) {
            self.declarations
                .insert(first_leaf(node).span.start_offset());
        }
        if node.kind == COMMENT {
            return;
        }
        if node.children.is_empty() {
            if is_nonempty(node) {
                self.tokens.push(node);
            }
            return;
        }
        let body = in_body || BODIES.contains(&node.kind.as_str());
        let namespace = node.kind == "namespaceDeclaration";
        for child in &node.children {
            // The statements of a namespace are declarations, so its list opens no body.
            if namespace && child.kind == "statementList" {
                for statement in &child.children {
                    self.collect(statement, in_body);
                }
            } else {
                self.collect(child, body);
            }
        }
    }

    /// Whether no token comes before the comment: the description of the file, as `@module` has.
    fn heads_file(&self, javadoc: &SyntaxNode) -> bool {
        self.tokens
            .first()
            .is_none_or(|token| token.span.start_offset() >= javadoc.span.end_offset())
    }

    fn starts_declaration(&self, javadoc: &SyntaxNode) -> bool {
        let end = javadoc.span.end_offset();
        let Some(index) = self
            .tokens
            .iter()
            .position(|token| token.span.start_offset() >= end)
        else {
            return false;
        };
        let starts = |at: usize| {
            self.tokens
                .get(at)
                .is_some_and(|token| self.declarations.contains(&token.span.start_offset()))
        };
        starts(index) || MODIFIERS.contains(&raw_text(self.tokens[index])) && starts(index + 1)
    }
}

/// Whether the comment is a directive for a tool, such as `/** @jsxImportSource x */` or
/// `/** @ts-ignore */`, which the tool needs in the form of a doc comment and which documents
/// nothing.
fn is_directive(comment: &str) -> bool {
    let body = comment.trim_start_matches("/**").trim_start();
    body.strip_prefix('@')
        .is_some_and(|tag| tag.starts_with("jsx") || tag.starts_with("ts-"))
}

impl JavadocPositionCheck {
    /// The check with the message of each finding; with `low_outside_body`, a javadoc outside a body
    /// that precedes no declaration is a `low` finding.
    #[must_use]
    pub const fn new(message: String, low_outside_body: bool) -> Self {
        Self { message, low_outside_body }
    }
}

impl RuleCheck for JavadocPositionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut positions = Positions::default();
        positions.collect(root, false);
        positions
            .javadocs
            .iter()
            .filter(|(javadoc, _)| {
                !is_directive(raw_text(javadoc))
                    && !positions.heads_file(javadoc)
                    && !positions.starts_declaration(javadoc)
                    && !is_type_annotation(javadoc)
            })
            .map(|(javadoc, in_body)| {
                let certainty = if *in_body || !self.low_outside_body { Certainty::High } else { Certainty::Low };
                RuleMatch::at(javadoc.span, self.message.clone()).with_certainty(certainty)
            })
            .collect()
    }
}

/// The type declarations that need a javadoc.
const TYPES: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "typeAliasDeclaration",
];
/// The keywords between a javadoc and a type declaration.
const KEYWORDS: [&str; 4] = ["export", "default", "declare", "abstract"];

/// Reports each class, interface, enum or type alias declaration without a javadoc directly before
/// it; with `public_only`, only exported ones.
#[derive(Debug, Clone)]
pub struct MissingJavadocTypeCheck {
    public_only: bool,
    message: String,
}

fn collect_types<'t>(
    node: &'t SyntaxNode,
    leaves: &mut Vec<&'t SyntaxNode>,
    declarations: &mut Vec<&'t SyntaxNode>,
) {
    if TYPES.contains(&node.kind.as_str()) {
        declarations.push(node);
    }
    if node.kind == COMMENT || node.children.is_empty() {
        if is_nonempty(node) {
            leaves.push(node);
        }
        return;
    }
    for child in &node.children {
        collect_types(child, leaves, declarations);
    }
}

pub(super) fn leaf_text(leaf: &SyntaxNode) -> String {
    if leaf.kind == COMMENT {
        raw_text(leaf).to_owned()
    } else {
        text(leaf)
    }
}

pub(super) fn keywords_start(leaves: &[&SyntaxNode], position: usize) -> usize {
    let mut start = position;
    while start > 0 && KEYWORDS.contains(&leaf_text(leaves[start - 1]).as_str()) {
        start -= 1;
    }
    start
}

fn documented(leaves: &[&SyntaxNode], position: usize) -> bool {
    let mut before = keywords_start(leaves, position);
    while before > 0 && is_line_comment(leaves[before - 1]) {
        before -= 1;
    }
    before > 0 && is_javadoc(leaves[before - 1])
}

pub(super) fn is_line_comment(leaf: &SyntaxNode) -> bool {
    leaf.kind == COMMENT && raw_text(leaf).starts_with("//")
}

pub(super) fn exported(leaves: &[&SyntaxNode], position: usize) -> bool {
    (keywords_start(leaves, position)..position).any(|index| leaf_text(leaves[index]) == "export")
}

impl MissingJavadocTypeCheck {
    /// The check; `public_only` limits it to exported declarations.
    #[must_use]
    pub const fn new(public_only: bool, message: String) -> Self {
        Self {
            public_only,
            message,
        }
    }
}

impl RuleCheck for MissingJavadocTypeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut leaves = Vec::new();
        let mut declarations = Vec::new();
        collect_types(root, &mut leaves, &mut declarations);
        leaves.sort_by_key(|leaf| leaf.span.start_offset());
        let index: BTreeMap<usize, usize> = leaves
            .iter()
            .enumerate()
            .map(|(position, leaf)| (leaf.span.start_offset(), position))
            .collect();
        declarations
            .iter()
            .filter(|declaration| {
                index
                    .get(&first_leaf(declaration).span.start_offset())
                    .is_some_and(|position| {
                        !documented(&leaves, *position)
                            && !(self.public_only && !exported(&leaves, *position))
                    })
            })
            .map(|declaration| RuleMatch::at(declaration.span, self.message.clone()))
            .collect()
    }
}
