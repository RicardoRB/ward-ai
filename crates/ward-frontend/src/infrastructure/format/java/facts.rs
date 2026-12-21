//! The parse-tree facts the Java layout reads: the rule kinds in pre-order, and the positions of
//! the tokens that need a rule's meaning, such as an argument list or an array initializer.

use super::atoms::{is_comment, is_eof, is_leaf, text_of};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::format::FormatRule;
use ward_analysis_api::domain::ir::SyntaxNode;

const OPEN_BRACE: &str = "{";
const ANGLE_RULES: [&str; 5] = [
    "typeParameters",
    "typeArguments",
    "nonWildcardTypeArguments",
    "typeArgumentsOrDiamond",
    "nonWildcardTypeArgumentsOrDiamond",
];
const GROUP_LISTS: [&str; 4] = [
    "arguments",
    "formalParameters",
    "recordHeader",
    "annotationFieldValues",
];

/// Token positions are indexes into the atoms of the source.
#[derive(Debug, Default)]
pub(super) struct Facts {
    pub(super) rules: Vec<FormatRule>,
    /// The opening parenthesis of a list that breaks one item per line.
    pub(super) group_opens: HashSet<usize>,
    /// The opening brace of an array initializer.
    pub(super) array_opens: HashSet<usize>,
    /// Tokens after which a line always breaks: a switch label colon and an enum constant comma.
    pub(super) hard_after: HashSet<usize>,
    /// The tokens that end an annotation.
    pub(super) annotation_ends: HashSet<usize>,
    /// The angle brackets of type arguments and type parameters.
    pub(super) angle_tokens: HashSet<usize>,
    /// The commas of an extends, implements or permits list.
    pub(super) list_commas: HashSet<usize>,
    /// The opening brace of a block inside an expression.
    pub(super) expression_blocks: HashSet<usize>,
}

/// Walks the tree once. `starts` maps the start offset of each token to its atom index.
pub(super) fn collect(tree: &SyntaxNode, starts: &HashMap<usize, usize>) -> Facts {
    let mut walk = Walk {
        starts,
        facts: Facts::default(),
    };
    walk.visit(tree, "");
    walk.facts
}

struct Walk<'a> {
    starts: &'a HashMap<usize, usize>,
    facts: Facts,
}

impl Walk<'_> {
    fn visit(&mut self, node: &SyntaxNode, parent: &str) {
        if is_leaf(node) {
            return;
        }
        self.facts.rules.push(FormatRule {
            kind: node.kind.to_string(),
            line: node.span.start_line(),
        });
        self.classify(node, parent);
        self.mark_expression_block(node, parent);
        for child in &node.children {
            self.visit(child, &node.kind);
        }
    }

    fn classify(&mut self, node: &SyntaxNode, parent: &str) {
        let kind = node.kind.as_str();
        if GROUP_LISTS.contains(&kind) {
            self.add_start(node, Set::Group);
        } else if is_array_initializer(node) {
            self.add_start(node, Set::Array);
        } else if kind == "annotation" {
            if let Some(last) = token_of(node, false) {
                self.insert(Set::AnnotationEnd, last);
            }
        } else {
            self.classify_separators(node, parent);
        }
    }

    fn classify_separators(&mut self, node: &SyntaxNode, parent: &str) {
        let kind = node.kind.as_str();
        if kind == "typeList" && parent != "nonWildcardTypeArguments" {
            self.add_terminals(node, ",", Set::ListComma);
        } else if kind == "enumConstants" {
            self.add_terminals(node, ",", Set::HardAfter);
        } else if kind == "switchBlockStatementGroup" || kind == "switchLabeledRule" {
            self.add_terminals(node, ":", Set::HardAfter);
        } else if ANGLE_RULES.contains(&kind) {
            self.add_terminals(node, "<", Set::Angle);
            self.add_terminals(node, ">", Set::Angle);
        }
    }

    fn mark_expression_block(&mut self, node: &SyntaxNode, parent: &str) {
        let kind = node.kind.as_str();
        if kind == "switchExpression" {
            self.add_terminals(node, OPEN_BRACE, Set::ExpressionBlock);
        } else if (kind == "classBody" && parent == "classCreatorRest")
            || (kind == "block" && parent == "lambdaBody")
        {
            self.add_start(node, Set::ExpressionBlock);
        }
    }

    fn add_start(&mut self, node: &SyntaxNode, set: Set) {
        if let Some(first) = token_of(node, true) {
            self.insert(set, first);
        }
    }

    fn add_terminals(&mut self, node: &SyntaxNode, text: &str, set: Set) {
        for child in &node.children {
            if is_leaf(child) && !is_comment(child) && !is_eof(child) && text_of(child) == text {
                self.insert(set, child);
            }
        }
    }

    fn insert(&mut self, set: Set, token: &SyntaxNode) {
        let Some(index) = self.starts.get(&token.span.start_offset()).copied() else {
            return;
        };
        let target = match set {
            Set::Group => &mut self.facts.group_opens,
            Set::Array => &mut self.facts.array_opens,
            Set::HardAfter => &mut self.facts.hard_after,
            Set::AnnotationEnd => &mut self.facts.annotation_ends,
            Set::Angle => &mut self.facts.angle_tokens,
            Set::ListComma => &mut self.facts.list_commas,
            Set::ExpressionBlock => &mut self.facts.expression_blocks,
        };
        target.insert(index);
    }
}

#[derive(Clone, Copy)]
enum Set {
    Group,
    Array,
    HardAfter,
    AnnotationEnd,
    Angle,
    ListComma,
    ExpressionBlock,
}

fn is_array_initializer(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "arrayInitializer" | "elementValueArrayInitializer" => true,
        "annotationValue" => token_of(node, true).is_some_and(|first| text_of(first) == OPEN_BRACE),
        _ => false,
    }
}

/// The first (or last) token of a subtree, comments left out.
fn token_of(node: &SyntaxNode, first: bool) -> Option<&SyntaxNode> {
    if is_leaf(node) {
        return (!is_comment(node) && !is_eof(node)).then_some(node);
    }
    if first {
        node.children.iter().find_map(|child| token_of(child, true))
    } else {
        node.children.iter().rev().find_map(|child| token_of(child, false))
    }
}
