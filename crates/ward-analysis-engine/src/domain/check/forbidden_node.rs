//! `forbidden-node`: reports each node of the filter's kinds that meets a condition.
use super::node_filter::NodeFilter;
use super::rule_check::RuleCheck;
use super::shape::Shape;
use super::walk::{COMMENT_KIND, Visit, first_leaf, leaf_text, leaves, spaced_text, text};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};

/// The keywords a pattern may name with a leading `^keyword`.
const KEYWORDS: [&str; 14] = [
    "assert",
    "new",
    "if",
    "for",
    "while",
    "do",
    "return",
    "throw",
    "try",
    "switch",
    "synchronized",
    "catch",
    "else",
    "super",
];
/// The node kinds that are functions, the scope of `scope-text`.
const FUNCTIONS: [&str; 6] = [
    "funcdef",
    "methodDeclaration",
    "constructorDeclaration",
    "functionBody",
    "method_declaration",
    "constructor_declaration",
];
const NAME_PLACEHOLDER: &str = "%name%";

/// An ancestor that stands directly in the body of a declaration of kind `in_kind` passes when its
/// text matches `text`, as an interface member without an access modifier does.
#[derive(Debug, Clone)]
pub struct Implicit {
    /// The kind of the declaration whose body holds the ancestor.
    pub in_kind: String,
    /// A pattern that the text of such an ancestor may match instead.
    pub text: JavaRegex,
}

/// Conditions on where a node stands; an empty part does not limit.
#[derive(Debug, Clone, Default)]
pub struct Position {
    /// A pattern found in the node's text when its tokens are joined by one space.
    pub spaced_text: Option<JavaRegex>,
    /// The kind of the nearest ancestor-or-self that must be the last child of its parent.
    pub last_in: String,
    /// A pattern that the text of the sibling before the `previous_of` node must not match.
    pub not_previous_text: Option<JavaRegex>,
    /// The kind whose previous sibling `not_previous_text` is tested on.
    pub previous_of: String,
    /// Shapes of which the sibling before the `previous_of` node must have none.
    pub not_previous_shapes: Vec<Shape>,
    /// The kind whose next sibling `not_next_tokens` is tested on; a lone child is looked at through
    /// its single-child wrappers, so the next statement of a top-level statement is found.
    pub next_of: String,
    /// The spellings of the first token that the sibling after the `next_of` node must not start with.
    pub not_next_tokens: BTreeSet<String>,
    /// Shapes of which the sibling after the `next_of` node must have none (`not-next-shape`).
    pub not_next_shapes: Vec<Shape>,
    /// The kinds of the ancestors that `every_ancestor_text` reads.
    pub every_ancestor_kinds: BTreeSet<String>,
    /// A pattern that the text of every ancestor of those kinds must match.
    pub every_ancestor_text: Option<JavaRegex>,
    /// Shapes of which every ancestor of those kinds must have one (`every-ancestor-shape`).
    pub every_ancestor_shapes: Vec<Shape>,
    /// Shapes of which no ancestor of those kinds may have one (`every-ancestor-not-shape`).
    pub every_ancestor_not_shapes: Vec<Shape>,
    /// The ancestors whose members have a default effective visibility.
    pub implicit: Option<Implicit>,
}

/// What else a node must have to be reported; an empty part does not limit.
#[derive(Debug, Clone, Default)]
pub struct Condition {
    /// Shapes of the syntax tree of which the node must have one (`shape`).
    pub shapes: Vec<Shape>,
    /// Shapes that report a node they match with high certainty although the check is low (`high-shape`).
    pub high_shapes: Vec<Shape>,
    /// Shapes of which the node must have none (`not-shape`).
    pub not_shapes: Vec<Shape>,
    /// Shapes of which the parent must have none (`not-parent-shape`).
    pub not_parent_shapes: Vec<Shape>,
    /// Shapes of which no node below this one may have one (`not-descendant-shape`).
    pub not_descendant_shapes: Vec<Shape>,
    /// Shapes of which the nearest enclosing function, or the file, must have one (`scope-shape`).
    pub scope_shapes: Vec<Shape>,
    /// Shapes of which that scope must have none (`not-scope-shape`).
    pub not_scope_shapes: Vec<Shape>,
    /// The kinds of node the scope shapes apply to; empty means every node (`scope-shape-for`).
    pub scope_shape_for: BTreeSet<String>,
    /// A pattern found in the node's text.
    pub text: Option<JavaRegex>,
    /// A pattern that no token of the node may match when it starts a line (`not-line-start-token`).
    pub not_line_start_token: Option<JavaRegex>,
    /// A pattern that no token of the node may match when it ends a line (`not-line-end-token`).
    pub not_line_end_token: Option<JavaRegex>,
    /// Kinds of which a direct child must exist.
    pub with_child: BTreeSet<String>,
    /// Kinds of which no direct child may exist (`comment` keeps a commented block out).
    pub without_child: BTreeSet<String>,
    /// Kinds of which the parent must be.
    pub parent: BTreeSet<String>,
    /// The kinds of the ancestors, nearest first, as `parent>grandparent`; `a|b` lists alternatives.
    pub path: String,
    /// A pattern found in the parent's text.
    pub parent_text: Option<JavaRegex>,
    /// An ancestor path, in the syntax of `path`, that the node must not follow.
    pub not_path: String,
    /// A pattern that the text of the whole file must not match.
    pub not_root_text: Option<JavaRegex>,
    /// A pattern that the text of the parent must not match.
    pub not_parent_text: Option<JavaRegex>,
    /// A pattern that the text of the nearest enclosing function, or of the file, must not match;
    /// `%name%` stands for the dotted name that starts the node's text.
    pub not_scope_text: String,
    /// A pattern that text must match, with the same placeholder.
    pub scope_text: String,
    /// The kinds of which the nearest ancestor is the one `not_ancestor_text` reads.
    pub ancestor_kinds: BTreeSet<String>,
    /// A pattern that the text of the nearest ancestor of one of `ancestor_kinds` must not match.
    pub not_ancestor_text: Option<JavaRegex>,
    /// The conditions on the node's place among its siblings and ancestors.
    pub position: Position,
    /// Shapes of which the parent must have one (`parent-shape`).
    pub parent_shapes: Vec<Shape>,
    /// Shapes of which the nearest ancestor of `ancestor_kinds` must have one (`ancestor-shape`).
    pub ancestor_shapes: Vec<Shape>,
    /// Shapes of which that ancestor must have none (`not-ancestor-shape`).
    pub not_ancestor_shapes: Vec<Shape>,
    /// Shapes of which the whole file must have none (`not-root-shape`).
    pub not_root_shapes: Vec<Shape>,
    /// Whether the node, as written, must hold no directive line (`without-directive-lines`): a
    /// `#if` line is hidden from the tree, so the node looks complete without it.
    pub without_directive_lines: bool,
}

/// Reports each node of the filter's kinds, limited by the [`Condition`] when it has any part.
#[derive(Debug, Clone)]
pub struct ForbiddenNodeCheck {
    filter: NodeFilter,
    condition: Condition,
    message: String,
    certainty: Certainty,
}

impl ForbiddenNodeCheck {
    /// A check over `filter`; `{value}` in `message` is the node's text.
    #[must_use]
    pub const fn new(filter: NodeFilter, condition: Condition, message: String) -> Self {
        Self {
            filter,
            condition,
            message,
            certainty: Certainty::High,
        }
    }

    /// The same check, reporting each match with `certainty`.
    #[must_use]
    pub fn with_certainty(self, certainty: Certainty) -> Self {
        Self { certainty, ..self }
    }
}

impl ForbiddenNodeCheck {
    fn certainty_of(&self, node: &SyntaxNode) -> Certainty {
        if self.condition.high_shapes.iter().any(|shape| shape.matches(node)) {
            Certainty::High
        } else {
            self.certainty
        }
    }
}

impl RuleCheck for ForbiddenNodeCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.filter
            .select(root, unit.path())
            .into_iter()
            .filter(|visit| self.condition.holds(visit) && self.condition.source_ok(visit.node, unit.text()))
            .map(|visit| {
                RuleMatch::at(
                    visit.node.span,
                    self.message
                        .replace("{value}", &text(visit.node))
                        .replace("{max}", ""),
                )
                .with_certainty(self.certainty_of(visit.node))
            })
            .collect()
    }
}

/// Whether a token of `node` that `pattern` matches whole sits on a later line than the token before it.
fn starts_a_line(pattern: &JavaRegex, node: &SyntaxNode) -> bool {
    leaves(node)
        .windows(2)
        .any(|pair| pair[1].span.start_line() > pair[0].span.end_line() && pattern.is_whole_match(leaf_text(pair[1])))
}

/// Whether a token of `node` that `pattern` matches whole is the last on its line, the next token being on a later one.
fn ends_a_line(pattern: &JavaRegex, node: &SyntaxNode) -> bool {
    leaves(node)
        .windows(2)
        .any(|pair| pair[1].span.start_line() > pair[0].span.end_line() && pattern.is_whole_match(leaf_text(pair[0])))
}

fn found(pattern: Option<&JavaRegex>, text: &str) -> bool {
    pattern.is_some_and(|p| p.is_match(text))
}

impl Condition {
    fn source_ok(&self, node: &SyntaxNode, source: &str) -> bool {
        !self.without_directive_lines || {
            let span = node.span;
            let written: String = source
                .chars()
                .skip(span.start_offset())
                .take(span.end_offset() - span.start_offset())
                .collect();
            !written.lines().any(|line| line.trim_start().starts_with('#'))
        }
    }

    fn holds(&self, visit: &Visit<'_>) -> bool {
        // The text of a node is costly to build, so the conditions on its kind come first, then
        // the node's own text, which is never longer than the text of a parent, scope or root.
        self.structure_ok(visit)
            && self.own_text_ok(visit)
            && self.surrounding_text_ok(visit)
            && self.position.holds(visit, &self.bound_by_shape(visit))
    }

    /// The `$name` captures of the shape that matched the node, which the ancestor shapes repeat (#1031).
    fn bound_by_shape(&self, visit: &Visit<'_>) -> Vec<(String, String)> {
        if self.position.every_ancestor_shapes.is_empty() && self.position.every_ancestor_not_shapes.is_empty() {
            return Vec::new();
        }
        self.shapes.iter().find_map(|shape| shape.bindings(visit.node)).unwrap_or_default()
    }

    fn structure_ok(&self, visit: &Visit<'_>) -> bool {
        self.shape_ok(visit)
            && self.child_ok(visit.node)
            && self.parent_ok(visit)
            && (self.path.is_empty() || follows(&self.path, visit))
            && (self.not_path.is_empty() || !follows(&self.not_path, visit))
            && self.surrounding_shape_ok(visit)
    }

    fn surrounding_shape_ok(&self, visit: &Visit<'_>) -> bool {
        let any = |shapes: &[Shape], node: &SyntaxNode| shapes.iter().any(|s| s.matches(node));
        let ancestor = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| self.ancestor_kinds.contains(&a.kind));
        (self.parent_shapes.is_empty()
            || visit.parent().is_some_and(|p| any(&self.parent_shapes, p)))
            && (self.ancestor_shapes.is_empty()
                || ancestor.is_some_and(|a| any(&self.ancestor_shapes, a)))
            && ancestor.is_none_or(|a| !any(&self.not_ancestor_shapes, a))
            && self.root_shape_ok(visit)
    }

    /// No `not-root-shape` fits the file; a `$name` of the shape that matched the node keeps its value.
    fn root_shape_ok(&self, visit: &Visit<'_>) -> bool {
        let Some(root) = visit.ancestors.first().filter(|_| !self.not_root_shapes.is_empty()) else {
            return true;
        };
        let bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        !self.not_root_shapes.iter().any(|shape| shape.matches_with(root, &bound))
    }

    fn surrounding_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.parent_text_ok(visit)
            && self.root_text_ok(visit)
            && self.not_parent_text_ok(visit)
            && self.scope_text_ok(visit)
            && self.not_ancestor_text_ok(visit)
    }

    fn own_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.text.as_ref().is_none_or(|pattern| {
            keyword_starts(pattern.pattern(), visit.node) && pattern.is_match(&text(visit.node))
        }) && self.not_line_start_token.as_ref().is_none_or(|pattern| !starts_a_line(pattern, visit.node))
            && self.not_line_end_token.as_ref().is_none_or(|pattern| !ends_a_line(pattern, visit.node))
    }

    fn shape_ok(&self, visit: &Visit<'_>) -> bool {
        (self.shapes.is_empty() || self.shapes.iter().any(|shape| shape.matches(visit.node)))
            && !self.not_shapes.iter().any(|shape| shape.matches(visit.node))
            && visit.parent().is_none_or(|parent| {
                !self.not_parent_shapes.iter().any(|shape| shape.matches(parent))
            })
            && !self.has_forbidden_descendant(visit.node)
    }

    fn has_forbidden_descendant(&self, node: &SyntaxNode) -> bool {
        !self.not_descendant_shapes.is_empty()
            && node.children.iter().any(|child| {
                self.not_descendant_shapes.iter().any(|shape| shape.matches(child))
                    || self.has_forbidden_descendant(child)
            })
    }

    fn child_ok(&self, node: &SyntaxNode) -> bool {
        (self.with_child.is_empty()
            || node
            .children
            .iter()
            .any(|child| self.with_child.contains(&child.kind)))
            && !node
                .children
                .iter()
                .any(|child| self.without_child.contains(&child.kind))
    }

    fn parent_ok(&self, visit: &Visit<'_>) -> bool {
        self.parent.is_empty()
            || visit
                .parent()
                .is_some_and(|p| self.parent.contains(&p.kind))
    }

    fn parent_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.parent_text.is_none()
            || visit
                .parent()
                .is_some_and(|p| found(self.parent_text.as_ref(), &text(p)))
    }

    fn not_parent_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.not_parent_text.is_none()
            || visit
                .parent()
                .is_none_or(|p| !found(self.not_parent_text.as_ref(), &text(p)))
    }

    fn root_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.not_root_text.is_none()
            || visit
                .ancestors
                .first()
                .is_none_or(|root| !found(self.not_root_text.as_ref(), &text(root)))
    }

    fn scope_text_ok(&self, visit: &Visit<'_>) -> bool {
        (self.not_scope_text.is_empty() || !scope_matches(visit, &self.not_scope_text))
            && (self.scope_text.is_empty() || scope_matches(visit, &self.scope_text))
            && self.scope_shape_ok(visit)
    }

    fn scope_shape_ok(&self, visit: &Visit<'_>) -> bool {
        if self.scope_shapes.is_empty() && self.not_scope_shapes.is_empty() {
            return true;
        }
        if !self.scope_shape_for.is_empty() && !self.scope_shape_for.contains(&visit.node.kind) {
            return true;
        }
        let Some(scope) = scope_of(visit) else { return false };
        // A `$name` of the shape that matched the node keeps its value in the scope shapes.
        let bound = self
            .shapes
            .iter()
            .find_map(|shape| shape.bindings(visit.node))
            .unwrap_or_default();
        (self.scope_shapes.is_empty()
            || self.scope_shapes.iter().any(|shape| shape.matches_with(scope, &bound)))
            && !self.not_scope_shapes.iter().any(|shape| shape.matches_with(scope, &bound))
    }

    fn not_ancestor_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.not_ancestor_text.is_none()
            || visit
                .ancestors
                .iter()
                .rev()
                .find(|a| self.ancestor_kinds.contains(&a.kind))
                .is_none_or(|a| !found(self.not_ancestor_text.as_ref(), &text(a)))
    }
}

/// The scope of the node: its nearest enclosing function, or the file.
fn scope_of<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    let outermost = visit.ancestors.first()?;
    Some(
        visit
            .ancestors
            .iter()
            .rev()
            .find(|a| FUNCTIONS.contains(&a.kind.as_str()))
            .unwrap_or(outermost),
    )
}

/// Whether the scope of the node, a function or the file, has text that fits `regex`.
fn scope_matches(visit: &Visit<'_>, regex: &str) -> bool {
    let Some(name) = first_name(&text(visit.node)) else {
        return false;
    };
    let Some(scope) = scope_of(visit) else {
        return false;
    };
    let pattern = regex.replace(NAME_PLACEHOLDER, &format!("\\Q{name}\\E"));
    JavaRegex::new(&pattern).is_ok_and(|compiled| compiled.is_match(&text(scope)))
}

/// The dotted name that starts `text`: `^[\w.]+`.
fn first_name(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// Whether `ancestors` of the visit follow the steps of `path`, nearest first; `a|b` alternatives.
fn follows(path: &str, visit: &Visit<'_>) -> bool {
    let steps: Vec<&str> = path.split('>').collect();
    steps.len() <= visit.ancestors.len()
        && steps.iter().enumerate().all(|(step, kinds)| {
            let kind = &visit.ancestors[visit.ancestors.len() - 1 - step].kind;
            kinds.split('|').any(|k| k == kind)
        })
}

/// Splits a regular expression at its top-level `|`.
fn alternatives(regex: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start, mut skip) = (0_i32, 0, false);
    for (index, c) in regex.char_indices() {
        if skip {
            skip = false;
            continue;
        }
        match c {
            '\\' => skip = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '|' if depth == 0 => {
                parts.push(&regex[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&regex[start..]);
    parts
}

/// The keyword that `^keyword` opens `alternative` with, when it is one of [`KEYWORDS`].
fn leading_keyword(alternative: &str) -> Option<&str> {
    let rest = alternative.strip_prefix('^')?;
    let word_end = rest
        .find(|c: char| !c.is_ascii_lowercase())
        .unwrap_or(rest.len());
    let word = &rest[..word_end];
    let glued = rest[word_end..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic());
    (!glued && KEYWORDS.contains(&word)).then_some(word)
}

/// A pattern whose every alternative starts with `^keyword` only matches nodes whose first token is
/// one of those keywords.
fn keyword_starts(pattern: &str, node: &SyntaxNode) -> bool {
    let Some(keywords) = alternatives(pattern)
        .into_iter()
        .map(leading_keyword)
        .collect::<Option<Vec<_>>>()
    else {
        return true;
    };
    first_leaf(node).is_none_or(|first| keywords.contains(&leaf_text(first)))
}

impl Position {
    pub(super) fn holds(&self, visit: &Visit<'_>, bound: &[(String, String)]) -> bool {
        self.spaced_ok(visit.node)
            && self.ancestors_ok(visit, bound)
            && (self.last_in.is_empty() || self.is_last(visit))
            && (self.previous_of.is_empty() || self.previous_ok(visit))
            && (self.next_of.is_empty() || self.next_ok(visit))
    }

    fn spaced_ok(&self, node: &SyntaxNode) -> bool {
        self.spaced_text
            .as_ref()
            .is_none_or(|p| p.is_match(&spaced_text(node)))
    }

    fn ancestors_ok(&self, visit: &Visit<'_>, bound: &[(String, String)]) -> bool {
        (0..visit.ancestors.len())
            .filter(|at| {
                self.every_ancestor_kinds
                    .contains(&visit.ancestors[*at].kind)
            })
            .all(|at| {
                self.ancestor_text_ok(&visit.ancestors, at)
                    && self.ancestor_shape_ok(visit.ancestors[at], bound)
            })
    }

    fn ancestor_text_ok(&self, ancestors: &[&SyntaxNode], at: usize) -> bool {
        if self.every_ancestor_text.is_none() {
            return true;
        }
        let own = text(ancestors[at]);
        found(self.every_ancestor_text.as_ref(), &own)
            || self.implicit.as_ref().is_some_and(|rule| {
                at >= 2 && ancestors[at - 2].kind == rule.in_kind && rule.text.is_match(&own)
            })
    }

    fn ancestor_shape_ok(&self, ancestor: &SyntaxNode, bound: &[(String, String)]) -> bool {
        (self.every_ancestor_shapes.is_empty()
            || self.every_ancestor_shapes.iter().any(|s| s.matches_with(ancestor, bound)))
            && !self.every_ancestor_not_shapes.iter().any(|s| s.matches_with(ancestor, bound))
    }

    fn is_last(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        index_of(&chain, &self.last_in)
            .filter(|at| *at > 0)
            .is_some_and(|at| {
                chain[at - 1]
                    .children
                    .last()
                    .is_some_and(|last| std::ptr::eq(last, chain[at]))
            })
    }

    fn previous_ok(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        let Some(at) = index_of(&chain, &self.previous_of).filter(|at| *at > 0) else {
            return true;
        };
        let siblings = &chain[at - 1].children;
        let own = siblings.iter().position(|s| std::ptr::eq(s, chain[at]));
        own.filter(|n| *n > 0).is_none_or(|n| {
            let before = &siblings[n - 1];
            !found(self.not_previous_text.as_ref(), &text(before))
                && !self
                    .not_previous_shapes
                    .iter()
                    .any(|shape| shape.matches_through_wrappers(before))
        })
    }
}

impl Position {
    fn next_ok(&self, visit: &Visit<'_>) -> bool {
        let chain = visit.chain();
        let Some(mut at) = index_of(&chain, &self.next_of).filter(|at| *at > 0) else {
            return true;
        };
        while at > 1 && chain[at - 1].children.len() == 1 {
            at -= 1;
        }
        let siblings = &chain[at - 1].children;
        let own = siblings.iter().position(|s| std::ptr::eq(s, chain[at]));
        // A comment between two items belongs to neither: the sibling that counts is the next node that is not one.
        let next = own.and_then(|n| siblings[n + 1..].iter().find(|s| s.kind != COMMENT_KIND));
        next.and_then(first_leaf)
            .is_none_or(|first| !self.not_next_tokens.contains(leaf_text(first)))
            && next.is_none_or(|after| {
                !self
                    .not_next_shapes
                    .iter()
                    .any(|shape| shape.matches_through_wrappers(after))
            })
    }
}

/// The index of the nearest node of `kind` in the chain.
fn index_of(chain: &[&SyntaxNode], kind: &str) -> Option<usize> {
    chain.iter().rposition(|node| node.kind == kind)
}
