//! `let x = x;` in an inner block, which moves a value there so that it is dropped when the block ends. Only a value
//! that the file shows to be `Copy` has nothing to drop. One that makes a `mut` binding immutable says something
//! too.
use super::derives::derived;
use crate::domain::trees::{all, child, children, find, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const PRIMITIVES: [&str; 16] = [
    "bool", "char", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64",
];

/// What the blocks around a place bind.
#[derive(Default, Clone)]
struct Bound {
    /// The names that belong to the nearest block: its own `let`s, and the patterns of what it is the body of.
    own: BTreeSet<String>,
    /// Whether each name in sight is shown to be `Copy`.
    copy: BTreeMap<String, bool>,
    /// The names bound with `mut`.
    mutable: BTreeSet<String>,
}

struct Scan {
    /// The types of the file that derive `Copy`.
    copies: BTreeSet<String>,
    /// The names of the patterns whose body is the next block below.
    pending: BTreeSet<String>,
    found: Vec<Span>,
}

/// The rebindings of the file that move a value into an inner block.
pub fn moves_into_blocks(root: &SyntaxNode) -> Vec<Span> {
    let mut copies = BTreeSet::new();
    copy_types(root, &mut copies);
    let mut scan = Scan { copies, pending: BTreeSet::new(), found: Vec::new() };
    scan.visit(root, &mut Bound::default());
    scan.found
}

fn copy_types(node: &SyntaxNode, found: &mut BTreeSet<String>) {
    if node.kind == "item" && derived(node).iter().any(|one| one == "Copy") {
        found.extend(child(node, "visItem").and_then(|v| find(v, "identifier")).map(text));
    }
    node.children.iter().for_each(|c| copy_types(c, found));
}

impl Scan {
    fn visit(&mut self, node: &SyntaxNode, bound: &mut Bound) {
        match node.kind.as_str() {
            "blockExpression" => {
                let mut inner = bound.clone();
                inner.own = std::mem::take(&mut self.pending);
                node.children.iter().for_each(|c| self.visit(c, &mut inner));
            }
            "function_" => self.children(node, &mut Bound::default()),
            // What the parameters of a closure bind ends with its body.
            "closureExpression" => self.scoped(|scan| scan.children(node, &mut bound.clone())),
            "matchArms" => self.arms(node, bound),
            "letStatement" => self.binding(node, bound),
            _ => self.children(node, bound),
        }
    }

    fn children(&mut self, node: &SyntaxNode, bound: &mut Bound) {
        for one in &node.children {
            let binds =
                matches!(one.kind.as_str(), "functionParameters" | "closureParameters" | "pattern" | "matchArm");
            // A parameter list says its types after the patterns in it, so it is read once they are.
            if one.kind == "functionParameters" {
                self.visit(one, bound);
                self.names_of(one, bound);
                continue;
            }
            if binds {
                self.names_of(one, bound);
            }
            self.visit(one, bound);
        }
    }

    /// Runs `walk` and then drops the pattern names it left waiting for a block.
    fn scoped(&mut self, walk: impl FnOnce(&mut Self)) {
        let waiting = self.pending.clone();
        walk(self);
        self.pending = waiting;
    }

    fn arms(&mut self, node: &SyntaxNode, bound: &Bound) {
        let waiting = self.pending.clone();
        let mut arm = bound.clone();
        for one in &node.children {
            if one.kind == "matchArm" {
                self.pending = waiting.clone();
                arm = bound.clone();
                self.names_of(one, &mut arm);
            }
            self.visit(one, &mut arm);
        }
        self.pending = waiting;
    }

    fn binding(&mut self, node: &SyntaxNode, bound: &mut Bound) {
        children(node, "expression").for_each(|c| self.visit(c, bound));
        let Some(pattern) = child(node, "patternNoTopAlt") else { return };
        let patterns = all(pattern, "identifierPattern");
        let names: Vec<(String, bool)> =
            patterns.iter().filter_map(|p| Some((name_of(p)?, child(p, "'mut'").is_some()))).collect();
        let value = child(node, "expression").map(text).unwrap_or_default();
        if let [(name, mutable)] = names.as_slice()
            && *name == value
        {
            let copy = bound.copy.get(name).copied().unwrap_or(false);
            let freezes = bound.mutable.contains(name) && !mutable;
            if !bound.own.contains(name) && !copy || freezes {
                self.found.push(node.span);
            }
            bound.own.insert(name.clone());
            mark(&mut bound.mutable, name, *mutable);
            return;
        }
        let copy = child(node, "type_").map(|t| self.is_copy(&text(t))).unwrap_or_else(|| is_literal(&value));
        for (name, mutable) in names {
            mark(&mut bound.mutable, &name, mutable);
            bound.own.insert(name.clone());
            bound.copy.insert(name, copy);
        }
    }

    /// Adds the names that a parameter list or pattern binds, a typed parameter with what its type says.
    fn names_of(&mut self, node: &SyntaxNode, bound: &mut Bound) {
        for pattern in all(node, "identifierPattern") {
            if let Some(name) = name_of(pattern) {
                bound.copy.remove(&name);
                mark(&mut bound.mutable, &name, child(pattern, "'mut'").is_some());
                self.pending.insert(name);
            }
        }
        for parameter in all(node, "functionParam") {
            let copy = child(parameter, "functionParamPattern")
                .and_then(|p| child(p, "type_"))
                .is_some_and(|t| self.is_copy(&text(t)));
            for pattern in all(parameter, "identifierPattern") {
                if let Some(name) = name_of(pattern) {
                    bound.copy.insert(name, copy);
                }
            }
        }
    }

    fn is_copy(&self, written: &str) -> bool {
        if let Some(inner) = written.strip_prefix("Option<").and_then(|t| t.strip_suffix('>')) {
            return self.is_copy(inner);
        }
        if let Some(inner) = written.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            return inner.split(',').filter(|part| !part.is_empty()).all(|part| self.is_copy(part));
        }
        if let Some((element, _)) = written.strip_prefix('[').and_then(|t| t.rsplit_once(';')) {
            return self.is_copy(element);
        }
        PRIMITIVES.contains(&written)
            || self.copies.contains(written)
            || (written.starts_with('&') && !written.starts_with("&mut"))
    }
}

fn mark(mutable: &mut BTreeSet<String>, name: &str, is: bool) {
    if is {
        mutable.insert(name.to_owned());
    } else {
        mutable.remove(name);
    }
}

fn name_of(pattern: &SyntaxNode) -> Option<String> {
    child(pattern, "identifier").map(text)
}

/// A number, a `bool` or a `char`, alone, in a tuple or in `Some`.
fn is_literal(value: &str) -> bool {
    if let Some(inner) = value.strip_prefix("Some(").or_else(|| value.strip_prefix('(')).and_then(|v| v.strip_suffix(')')) {
        return inner.split(',').filter(|part| !part.is_empty()).all(is_literal);
    }
    value == "true" || value == "false" || value.starts_with(|c: char| c.is_ascii_digit() || c == '\'')
}
