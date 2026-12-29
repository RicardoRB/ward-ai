//! The values whose `Debug` may write line breaks as they are, so a macro that writes one with
//! `Debug` does not escape it: an error or report, whose message is often written raw, a value of
//! a type with a hand-written `Debug`, and what an unknown macro makes. Names are judged by every
//! binding of the enclosing function, without telling its scopes apart.

use crate::domain::trees::{all, child, find, is_token, leaves, name, text};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The macros whose value holds no message that is written raw.
const PLAIN_MACROS: [&str; 7] = ["format", "format_args", "vec", "concat", "stringify", "env", "include_str"];
/// The methods whose closure takes the error.
const ERROR_METHODS: [&str; 4] = ["map_err", "unwrap_or_else", "or_else", "inspect_err"];
const RAW_SUFFIXES: [&str; 2] = ["Error", "Report"];
const BEFORE_VALUE: [&str; 6] = ["&", "&&", "*", "(", "mut", "ref"];

/// What is raw in one file, found only when it is first asked for.
pub(super) struct RawDebug<'a> {
    tree: &'a SyntaxNode,
    /// The types with a hand-written `Debug`.
    written: OnceCell<HashSet<String>>,
    /// The raw names of each function, by where it starts.
    names: HashMap<usize, Rc<HashSet<String>>>,
}

impl<'a> RawDebug<'a> {
    pub(super) fn of(tree: &'a SyntaxNode) -> Self {
        Self { tree, written: OnceCell::new(), names: HashMap::new() }
    }

    /// Whether the value spelled by the tokens `words`, inside `function`, may be written raw.
    pub(super) fn holds(&mut self, words: &[String], function: Option<&SyntaxNode>) -> bool {
        let Some(root) = words.iter().find(|w| is_word(w) && !BEFORE_VALUE.contains(&w.as_str())) else {
            return false;
        };
        self.made_raw(words) || function.is_some_and(|f| self.names_of(f).contains(root))
    }

    fn written(&self) -> &HashSet<String> {
        self.written.get_or_init(|| all(self.tree, "traitImpl").into_iter().filter_map(debug_of).collect())
    }

    fn raw_type(&self, segment: &str) -> bool {
        RAW_SUFFIXES.iter().any(|suffix| segment.ends_with(suffix)) || self.written().contains(segment)
    }

    /// Whether `words` start with a macro that is not plain, or with a path that names a raw
    /// type, as a constructor call and a struct literal do.
    fn made_raw(&self, words: &[String]) -> bool {
        let start = words.iter().position(|w| !BEFORE_VALUE.contains(&w.as_str())).unwrap_or(words.len());
        let mut at = start;
        let mut segments = Vec::new();
        while let Some(segment) = words.get(at).filter(|w| is_word(w)) {
            segments.push(segment.as_str());
            if words.get(at + 1).is_none_or(|w| w != "::") {
                break;
            }
            at += 2;
        }
        if words.get(at + 1).is_some_and(|w| w == "!") {
            return segments.last().is_some_and(|called| !PLAIN_MACROS.contains(called));
        }
        segments.iter().any(|segment| self.raw_type(segment))
    }

    fn names_of(&mut self, function: &SyntaxNode) -> Rc<HashSet<String>> {
        let start = function.span.start_offset();
        if let Some(known) = self.names.get(&start) {
            return Rc::clone(known);
        }
        let mut found = HashSet::new();
        self.bindings(function, &mut found);
        if self.in_raw_impl(function) {
            found.insert("self".to_owned());
        }
        let found = Rc::new(found);
        self.names.insert(start, Rc::clone(&found));
        found
    }

    fn in_raw_impl(&self, function: &SyntaxNode) -> bool {
        ["inherentImpl", "traitImpl"]
            .iter()
            .flat_map(|kind| all(self.tree, kind))
            .filter(|i| i.span.start_offset() <= function.span.start_offset() && function.span.end_offset() <= i.span.end_offset())
            .filter_map(implemented)
            .any(|of| self.raw_type(&of))
    }

    fn bindings(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        match node.kind.as_str() {
            "tupleStructPattern" if is_error_pattern(node) => bound(node, found),
            "letStatement" => self.of_let(node, found),
            "functionParamPattern" | "closureParam" => self.of_typed(node, found),
            "expression" => error_closures(node, found),
            _ => {}
        }
        node.children.iter().for_each(|c| self.bindings(c, found));
    }

    /// The names that a parameter or `let` binds with a raw written type.
    fn of_typed(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        if child(node, "type_").is_some_and(|written| words(written).iter().any(|w| self.raw_type(w))) {
            node.children.iter().filter(|c| c.kind.starts_with("pattern")).for_each(|c| bound(c, found));
        }
    }

    fn of_let(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        self.of_typed(node, found);
        if child(node, "expression").is_some_and(|value| self.made_raw(&words(value)))
            && let Some(pattern) = child(node, "patternNoTopAlt")
        {
            bound(pattern, found);
        }
    }
}

/// The tokens of `node`.
pub(super) fn words(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(text).collect()
}

pub(super) fn is_word(written: &str) -> bool {
    written.starts_with(|c: char| c == '_' || c.is_alphabetic())
}

/// The names that the pattern `node` binds.
fn bound(node: &SyntaxNode, found: &mut HashSet<String>) {
    if node.kind == "identifierPattern"
        && let Some(identifier) = child(node, "identifier")
    {
        found.insert(name(identifier));
    }
    node.children.iter().for_each(|c| bound(c, found));
}

fn is_error_pattern(node: &SyntaxNode) -> bool {
    node.children.first().map(text).is_some_and(|path| path == "Err" || path.ends_with("::Err"))
}

/// The parameters of the closures that a method such as `map_err` hands the error to.
fn error_closures(call: &SyntaxNode, found: &mut HashSet<String>) {
    let [_, dot, method, ..] = call.children.as_slice() else {
        return;
    };
    if !is_token(dot, "'.'") || !ERROR_METHODS.contains(&text(method).as_str()) {
        return;
    }
    let parameters = child(call, "callParams").into_iter().flat_map(|p| all(p, "closureParameters"));
    parameters.for_each(|p| bound(p, found));
}

/// The name of the type that an `impl` block is for.
fn implemented(block: &SyntaxNode) -> Option<String> {
    let segment = find(child(block, "type_")?, "typePathSegment")?;
    find(segment, "identifier").map(name)
}

/// The type of a hand-written `impl .. Debug for Type`.
fn debug_of(block: &SyntaxNode) -> Option<String> {
    let at = block.children.iter().position(|c| is_token(c, "'for'"))?;
    let written = text(block.children.get(at.checked_sub(1)?)?);
    let last = written.rsplit("::").next()?;
    (last == "Debug").then(|| implemented(block)).flatten()
}
