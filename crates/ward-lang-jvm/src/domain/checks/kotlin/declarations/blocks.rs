//! Empty bodies: blocks, `when` without entries and bare primary constructors.
use super::child;
use crate::domain::checks::kotlin::source_tokens::{descendants, text_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const BLOCK: &str = "block";
const CLASS_BODY: &str = "classBody";
const BODY: &str = "controlStructureBody";
const ELSE: &str = "'else'";
const FUNCTION_LITERAL: &str = "functionLiteral";
const END_OF_FILE: &str = "<EOF>";

/// Reports an empty Kotlin block, detekt's `empty-blocks` family. With an `after` token the body
/// is the block that follows that token in the owner, such as the one after `)` of an `if`;
/// without it the body is the owner's own `block` or `classBody`, or the owner itself when it has
/// neither. A body that holds a comment is not empty, as in detekt.
pub struct KotlinEmptyBlockCheck {
    /// The owner kinds whose body is checked.
    pub kinds: BTreeSet<String>,
    /// The token kind before the body, or empty for the owner's own body.
    pub after: String,
    /// The message reported at the body.
    pub message: String,
}

impl KotlinEmptyBlockCheck {
    fn body_of<'a>(&self, owner: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
        if self.after.is_empty() {
            return Some(
                owner
                    .children
                    .iter()
                    .find(|c| c.kind == BLOCK || c.kind == CLASS_BODY)
                    .unwrap_or(owner),
            );
        }
        self.body_after(owner)
    }

    fn body_after<'a>(&self, owner: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
        let mut seen = false;
        for child in &owner.children {
            if seen {
                match child.kind.as_str() {
                    ELSE => return None,
                    BLOCK => return Some(child),
                    BODY => return brace_body(child),
                    _ => {}
                }
            }
            seen = seen || child.kind == self.after;
        }
        None
    }
}

/// Follows the single-child chain of a body to its braces. The parser reads `{ }` after
/// `if (...)` as a function literal inside an expression, so that node counts as a block.
fn brace_body(body: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = body;
    while current.kind != BLOCK && current.kind != FUNCTION_LITERAL {
        let mut significant = current.children.iter().filter(|c| c.kind != COMMENT_KIND);
        let (Some(only), None) = (significant.next(), significant.next()) else {
            return None;
        };
        current = only;
    }
    Some(current)
}

fn has_content(node: &SyntaxNode) -> bool {
    if node.kind == COMMENT_KIND {
        return true;
    }
    if node.children.is_empty() {
        let text = text_of(node);
        return !text.trim().is_empty() && text != "{" && text != "}" && text != END_OF_FILE;
    }
    node.children.iter().any(has_content)
}

impl RuleCheck for KotlinEmptyBlockCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter(|visit| !is_drain_loop(visit.node))
            .filter_map(|visit| self.body_of(visit.node))
            .filter(|body| !has_content(body))
            .map(|body| RuleMatch::at(body.span, self.message.clone()))
            .collect()
    }
}

/// A `while` whose condition calls something does its work there (`while (source.read(buffer) != -1L) {}`),
/// so its empty body is the point and the loop cannot be removed.
fn is_drain_loop(owner: &SyntaxNode) -> bool {
    owner.kind == "whileExpression"
        && owner
            .children
            .iter()
            .filter(|c| c.kind != BODY)
            .any(|c| descendants(c).iter().any(|n| n.kind == "callSuffix"))
}

/// Reports a `when` with no entries, as detekt's `empty-blocks` does. A `when` that holds a
/// comment is not empty.
pub struct KotlinEmptyWhenCheck {
    /// The message reported at the `when`.
    pub message: String,
}

impl RuleCheck for KotlinEmptyWhenCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "whenExpression")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|when| {
                child(when, "whenEntry").is_none()
                    && descendants(when).iter().all(|n| n.kind != COMMENT_KIND)
            })
            .map(|when| RuleMatch::at(when.span, self.message.clone()))
            .collect()
    }
}

/// Reports a primary constructor that takes no arguments and has no annotation or visibility
/// modifier, as detekt's `empty-blocks` does. It skips expect and actual classes, and a class
/// whose secondary constructor calls `this()`, because removing the primary constructor would
/// break that call.
pub struct KotlinEmptyConstructorCheck {
    /// The message reported at the constructor.
    pub message: String,
}

impl RuleCheck for KotlinEmptyConstructorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "primaryConstructor")
            .into_iter()
            .filter(|visit| {
                visit.parent().is_some_and(|clazz| {
                    clazz.kind == "classDeclaration" && is_removable(visit.node, clazz)
                }) && !visit.ancestors.iter().any(|outer| is_multiplatform(outer))
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

fn is_removable(constructor: &SyntaxNode, clazz: &SyntaxNode) -> bool {
    is_bare(&text(constructor)) && !is_multiplatform(clazz) && !calls_this(clazz)
}

/// Whether the text is `()` or `constructor()`, spaces allowed inside.
fn is_bare(text: &str) -> bool {
    let rest = text
        .strip_prefix("constructor")
        .map_or(text, str::trim_start);
    rest.strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .is_some_and(|inner| inner.trim().is_empty())
}

fn is_multiplatform(clazz: &SyntaxNode) -> bool {
    clazz
        .children
        .iter()
        .filter(|c| c.kind == "modifierList")
        .flat_map(|c| leaves(c))
        .any(|leaf| matches!(text_of(leaf), "expect" | "actual"))
}

fn calls_this(clazz: &SyntaxNode) -> bool {
    clazz
        .children
        .iter()
        .filter(|c| c.kind == CLASS_BODY)
        .flat_map(|body| &body.children)
        .filter(|member| member.kind == "classMemberDeclaration")
        .flat_map(|member| &member.children)
        .filter(|c| c.kind == "secondaryConstructor")
        .flat_map(|secondary| &secondary.children)
        .filter(|c| c.kind == "constructorDelegationCall")
        .any(|call| {
            let compact: String = text(call).chars().filter(|c| !c.is_whitespace()).collect();
            compact.contains("this()")
        })
}
