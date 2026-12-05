//! The module references of one file, found by one walk over its syntax tree.

use crate::domain::trees::{child, children, is_token, name, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Reference, Span, SyntaxNode};

const MODULE: &str = "module";
const USE_TREE: &str = "useTree";
const SELF: &str = "self";
const SUPER: &str = "super";

/// The references of `tree` in source order.
pub(super) fn references(tree: &SyntaxNode) -> Vec<Reference> {
    let mut children = HashSet::new();
    collect_children(tree, &mut children);
    let mut walk = Walk { references: Vec::new(), inline: Vec::new(), children };
    walk.walk(tree);
    walk.references
}

/// The names of the modules the file declares at its top level, which a path may start with.
fn collect_children(node: &SyntaxNode, found: &mut HashSet<String>) {
    if node.kind == MODULE {
        found.insert(module_name(node));
        return;
    }
    node.children.iter().for_each(|child| collect_children(child, found));
}

fn module_name(node: &SyntaxNode) -> String {
    child(node, "identifier").map(name).unwrap_or_default()
}

fn has_token(node: &SyntaxNode, token: &str) -> bool {
    node.children.iter().any(|child| is_token(child, token))
}

struct Walk {
    references: Vec<Reference>,
    inline: Vec<String>,
    children: HashSet<String>,
}

impl Walk {
    fn walk(&mut self, node: &SyntaxNode) {
        if node.kind == MODULE {
            self.module(node);
        } else if node.kind == "useDeclaration" {
            if let Some(tree) = child(node, USE_TREE) {
                self.use_tree(tree, &[]);
            }
        } else {
            node.children.iter().for_each(|child| self.walk(child));
        }
    }

    fn module(&mut self, node: &SyntaxNode) {
        let name = module_name(node);
        if has_token(node, "';'") {
            self.emit(vec![SELF.to_owned(), name], node.span);
            return;
        }
        self.inline.push(name);
        node.children.iter().for_each(|child| self.walk(child));
        self.inline.pop();
    }

    fn use_tree(&mut self, tree: &SyntaxNode, prefix: &[String]) {
        let path = child(tree, "simplePath");
        let mut segments = prefix.to_vec();
        if let Some(path) = path {
            segments.extend(children(path, "simplePathSegment").map(text));
        }
        if has_token(tree, "'{'") {
            for inner in children(tree, USE_TREE) {
                self.use_tree(inner, &segments);
            }
        } else if has_token(tree, "'*'") || path.is_some() {
            if segments.len() > 1 && segments.last().is_some_and(|last| last == SELF) {
                segments.pop();
            }
            self.emit(segments, path.map_or(tree.span, |p| p.span));
        }
    }

    fn emit(&mut self, segments: Vec<String>, span: Span) {
        if !segments.is_empty() {
            let specifier = self.rewritten(segments).join("::");
            self.references.push(Reference { specifier, span, type_checking: false });
        }
    }

    /// A path written inside inline modules, as a path from the file's own module.
    fn rewritten(&self, segments: Vec<String>) -> Vec<String> {
        let first = segments[0].as_str();
        if first == SELF {
            return [vec![SELF.to_owned()], self.inline.clone(), segments[1..].to_vec()].concat();
        }
        if first == SUPER {
            let ups = segments.iter().take_while(|s| *s == SUPER).count();
            let rest = segments[ups..].to_vec();
            if ups <= self.inline.len() {
                let kept = self.inline[..self.inline.len() - ups].to_vec();
                return [vec![SELF.to_owned()], kept, rest].concat();
            }
            return [vec![SUPER.to_owned(); ups - self.inline.len()], rest].concat();
        }
        if self.inline.is_empty() && self.children.contains(first) {
            return [vec![SELF.to_owned()], segments].concat();
        }
        segments
    }
}
